use axum::{
    Router,
    routing::{delete, get, post, put},
};
use std::sync::Arc;
use tower_http::trace::TraceLayer;

use crate::{
    build_cors_layer, config::HubConfig, middleware, middleware::api_key::scopes, routes,
    state::AppState,
};
use routes::{
    api_key, bindings, certificates, client, core_version, health, inbound_host, install, login,
    logs, metrics, metrics_export, node_group, nodes, onlines, protocol, protocol_preset,
    relay_rule, subscription, system_update, traffic, usage, webhook,
};

/// Build the full HTTP router including protected API, public routes, CORS, and tracing.
pub fn build_app(state: Arc<AppState>, hub_config: &HubConfig) -> Router {
    // Static file serving for the React web app.
    // API routes take precedence; anything else falls back to the SPA.
    let static_service = tower_http::services::ServeDir::new(&hub_config.static_dir).fallback(
        tower_http::services::ServeFile::new(hub_config.static_dir.join("index.html")),
    );

    // Protected API routes (require API Key)
    // Note: axum's MethodRouter::route_layer applies to all methods on the same
    // path, so read/write endpoints must be registered as separate routes to
    // enforce different scopes.
    let protected_api = Router::new()
        // Nodes
        .route(
            "/api/v1/nodes",
            get(nodes::list_nodes)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_READ)),
        )
        .route(
            "/api/v1/nodes",
            post(nodes::create_node)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        .route(
            "/api/v1/nodes/{id}",
            get(nodes::get_node).route_layer(middleware::api_key::scope_layer(scopes::NODES_READ)),
        )
        .route(
            "/api/v1/nodes/{id}",
            put(nodes::update_node)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        .route(
            "/api/v1/nodes/{id}",
            delete(nodes::delete_node)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        .route("/api/v1/nodes/{id}/push", post(nodes::push_config))
        .route(
            "/api/v1/nodes/{id}/agent-update",
            get(routes::node_maintenance::agent_update)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_READ)),
        )
        .route(
            "/api/v1/nodes/{id}/core-control",
            post(routes::node_maintenance::core_control)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        .route(
            "/api/v1/nodes/pending-updates",
            get(nodes::list_pending_updates)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_READ)),
        )
        .route(
            "/api/v1/nodes/push-pending",
            post(nodes::push_pending)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        .route(
            "/api/v1/nodes/{id}/binaries",
            get(nodes::list_core_binaries),
        )
        .route(
            "/api/v1/nodes/{id}/binaries/{file}",
            delete(nodes::delete_core_binary),
        )
        .route(
            "/api/v1/nodes/{id}/install-command",
            post(install::node_install_command)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        .route(
            "/api/v1/nodes/{id}/logs",
            get(nodes::query_node_logs)
                .route_layer(middleware::api_key::scope_layer(scopes::LOGS_READ)),
        )
        // Node Groups
        .route(
            "/api/v1/groups",
            get(node_group::list_groups)
                .route_layer(middleware::api_key::scope_layer(scopes::GROUPS_READ)),
        )
        .route(
            "/api/v1/groups",
            post(node_group::create_group)
                .route_layer(middleware::api_key::scope_layer(scopes::GROUPS_WRITE)),
        )
        .route(
            "/api/v1/groups/{id}",
            get(node_group::get_group)
                .route_layer(middleware::api_key::scope_layer(scopes::GROUPS_READ)),
        )
        .route(
            "/api/v1/groups/{id}",
            put(node_group::update_group)
                .route_layer(middleware::api_key::scope_layer(scopes::GROUPS_WRITE)),
        )
        .route(
            "/api/v1/groups/{id}",
            delete(node_group::delete_group)
                .route_layer(middleware::api_key::scope_layer(scopes::GROUPS_WRITE)),
        )
        // Protocol Configs
        .route(
            "/api/v1/protocols",
            get(protocol::list_configs)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_READ)),
        )
        .route(
            "/api/v1/protocols",
            post(protocol::create_config)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_WRITE)),
        )
        .route(
            "/api/v1/protocols/{id}",
            get(protocol::get_config)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_READ)),
        )
        .route(
            "/api/v1/protocols/{id}",
            put(protocol::update_config)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_WRITE)),
        )
        .route(
            "/api/v1/protocols/{id}",
            delete(protocol::delete_config)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_WRITE)),
        )
        .route(
            "/api/v1/utils/generate-reality-keys",
            get(protocol::generate_reality_keys)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_READ)),
        )
        .route(
            "/api/v1/protocols/presets",
            get(protocol_preset::list_available_presets)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_READ)),
        )
        .route(
            "/api/v1/protocols/presets",
            post(protocol_preset::apply_preset)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_WRITE)),
        )
        // Core Versions
        .route(
            "/api/v1/core-versions",
            get(core_version::list_core_versions)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_READ)),
        )
        .route(
            "/api/v1/core-versions",
            post(core_version::save_core_versions)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_WRITE)),
        )
        .route(
            "/api/v1/core-versions/upstream",
            get(core_version::list_upstream_versions)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_READ)),
        )
        .route(
            "/api/v1/core-versions/{id}",
            delete(core_version::delete_core_version)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_WRITE)),
        )
        .route(
            "/api/v1/core-versions/{id}/activate",
            post(core_version::activate_core_version)
                .route_layer(middleware::api_key::scope_layer(scopes::PROTOCOLS_WRITE)),
        )
        // Certificates
        .route(
            "/api/v1/certificates",
            get(certificates::list_certificates)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_READ)),
        )
        .route(
            "/api/v1/certificates",
            post(certificates::create_certificate)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        .route(
            "/api/v1/certificates/{id}/renew",
            post(certificates::renew_certificate)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        .route(
            "/api/v1/certificates/{id}",
            delete(certificates::delete_certificate)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        // Node Bindings
        .route(
            "/api/v1/bindings",
            get(bindings::list_bindings)
                .route_layer(middleware::api_key::scope_layer(scopes::BINDINGS_READ)),
        )
        .route(
            "/api/v1/bindings",
            post(bindings::create_binding)
                .route_layer(middleware::api_key::scope_layer(scopes::BINDINGS_WRITE)),
        )
        .route(
            "/api/v1/bindings/{id}",
            put(bindings::update_binding)
                .route_layer(middleware::api_key::scope_layer(scopes::BINDINGS_WRITE)),
        )
        .route(
            "/api/v1/bindings/{id}",
            delete(bindings::delete_binding)
                .route_layer(middleware::api_key::scope_layer(scopes::BINDINGS_WRITE)),
        )
        // Relay Rules
        .route(
            "/api/v1/relay-rules",
            get(relay_rule::list_relay_rules)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_READ)),
        )
        .route(
            "/api/v1/relay-rules/library",
            get(relay_rule::library)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_READ)),
        )
        .route(
            "/api/v1/relay-rules",
            post(relay_rule::create_relay_rule)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        .route(
            "/api/v1/relay-rules/{id}",
            put(relay_rule::update_relay_rule)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        .route(
            "/api/v1/relay-rules/{id}",
            delete(relay_rule::delete_relay_rule)
                .route_layer(middleware::api_key::scope_layer(scopes::NODES_WRITE)),
        )
        // Inbound Hosts (user-facing address overrides)
        .route(
            "/api/v1/hosts",
            get(inbound_host::list_hosts)
                .route_layer(middleware::api_key::scope_layer(scopes::BINDINGS_READ)),
        )
        .route(
            "/api/v1/hosts",
            post(inbound_host::create_host)
                .route_layer(middleware::api_key::scope_layer(scopes::BINDINGS_WRITE)),
        )
        .route(
            "/api/v1/hosts/{id}",
            get(inbound_host::get_host)
                .route_layer(middleware::api_key::scope_layer(scopes::BINDINGS_READ)),
        )
        .route(
            "/api/v1/hosts/{id}",
            put(inbound_host::update_host)
                .route_layer(middleware::api_key::scope_layer(scopes::BINDINGS_WRITE)),
        )
        .route(
            "/api/v1/hosts/{id}",
            delete(inbound_host::delete_host)
                .route_layer(middleware::api_key::scope_layer(scopes::BINDINGS_WRITE)),
        )
        // Clients
        .route(
            "/api/v1/clients",
            get(client::list_clients)
                .route_layer(middleware::api_key::scope_layer(scopes::CLIENTS_READ)),
        )
        .route(
            "/api/v1/clients",
            post(client::create_client)
                .route_layer(middleware::api_key::scope_layer(scopes::CLIENTS_WRITE)),
        )
        .route(
            "/api/v1/clients/{id}",
            get(client::get_client)
                .route_layer(middleware::api_key::scope_layer(scopes::CLIENTS_READ)),
        )
        .route(
            "/api/v1/clients/{id}",
            put(client::update_client)
                .route_layer(middleware::api_key::scope_layer(scopes::CLIENTS_WRITE)),
        )
        .route(
            "/api/v1/clients/{id}",
            delete(client::delete_client)
                .route_layer(middleware::api_key::scope_layer(scopes::CLIENTS_WRITE)),
        )
        // Subscription Templates
        .route(
            "/api/v1/templates",
            get(subscription::list_templates)
                .route_layer(middleware::api_key::scope_layer(scopes::TEMPLATES_READ)),
        )
        .route(
            "/api/v1/templates",
            post(subscription::create_template)
                .route_layer(middleware::api_key::scope_layer(scopes::TEMPLATES_WRITE)),
        )
        .route(
            "/api/v1/templates/{id}",
            put(subscription::update_template)
                .route_layer(middleware::api_key::scope_layer(scopes::TEMPLATES_WRITE)),
        )
        .route(
            "/api/v1/templates/{id}",
            delete(subscription::delete_template)
                .route_layer(middleware::api_key::scope_layer(scopes::TEMPLATES_WRITE)),
        )
        // Subscriptions
        .route(
            "/api/v1/subscriptions",
            get(subscription::list_subscriptions)
                .route_layer(middleware::api_key::scope_layer(scopes::SUBSCRIPTIONS_READ)),
        )
        .route(
            "/api/v1/subscriptions",
            post(subscription::create_subscription).route_layer(middleware::api_key::scope_layer(
                scopes::SUBSCRIPTIONS_WRITE,
            )),
        )
        .route(
            "/api/v1/subscriptions/{id}",
            put(subscription::update_subscription).route_layer(middleware::api_key::scope_layer(
                scopes::SUBSCRIPTIONS_WRITE,
            )),
        )
        .route(
            "/api/v1/subscriptions/{id}",
            delete(subscription::delete_subscription).route_layer(
                middleware::api_key::scope_layer(scopes::SUBSCRIPTIONS_WRITE),
            ),
        )
        // API Keys
        .route(
            "/api/v1/api-keys",
            get(api_key::list_keys)
                .route_layer(middleware::api_key::scope_layer(scopes::API_KEYS_READ)),
        )
        .route(
            "/api/v1/api-keys",
            post(api_key::create_key)
                .route_layer(middleware::api_key::scope_layer(scopes::API_KEYS_WRITE)),
        )
        .route(
            "/api/v1/api-keys/{id}",
            put(api_key::update_key)
                .route_layer(middleware::api_key::scope_layer(scopes::API_KEYS_WRITE)),
        )
        .route(
            "/api/v1/api-keys/{id}",
            delete(api_key::delete_key)
                .route_layer(middleware::api_key::scope_layer(scopes::API_KEYS_WRITE)),
        )
        // Traffic
        .route(
            "/api/v1/traffic",
            get(traffic::query_traffic)
                .route_layer(middleware::api_key::scope_layer(scopes::TRAFFIC_READ)),
        )
        // Usage
        .route(
            "/api/v1/usage",
            get(usage::query_usage)
                .route_layer(middleware::api_key::scope_layer(scopes::TRAFFIC_READ)),
        )
        .route(
            "/api/v1/usage/summary",
            get(usage::usage_summary)
                .route_layer(middleware::api_key::scope_layer(scopes::TRAFFIC_READ)),
        )
        .route(
            "/api/v1/clients/{id}/reset-traffic",
            post(client::reset_client_traffic)
                .route_layer(middleware::api_key::scope_layer(scopes::CLIENTS_WRITE)),
        )
        // Metrics
        .route(
            "/api/v1/metrics",
            get(metrics::query_metrics)
                .route_layer(middleware::api_key::scope_layer(scopes::METRICS_READ)),
        )
        .route(
            "/api/v1/metrics/{node_id}/latest",
            get(metrics::latest_metrics)
                .route_layer(middleware::api_key::scope_layer(scopes::METRICS_READ)),
        )
        // Onlines
        .route(
            "/api/v1/onlines",
            get(onlines::list_onlines)
                .route_layer(middleware::api_key::scope_layer(scopes::ONLINES_READ)),
        )
        .route(
            "/api/v1/onlines/count",
            get(onlines::get_online_count)
                .route_layer(middleware::api_key::scope_layer(scopes::ONLINES_READ)),
        )
        .route(
            "/api/v1/clients/{id}/ips",
            get(onlines::get_client_ips)
                .route_layer(middleware::api_key::scope_layer(scopes::ONLINES_READ)),
        )
        // Webhooks
        .route(
            "/api/v1/webhooks",
            get(webhook::list_webhooks)
                .route_layer(middleware::api_key::scope_layer(scopes::WEBHOOKS_READ)),
        )
        .route(
            "/api/v1/webhooks",
            post(webhook::create_webhook)
                .route_layer(middleware::api_key::scope_layer(scopes::WEBHOOKS_WRITE)),
        )
        .route(
            "/api/v1/webhooks/{id}",
            put(webhook::update_webhook)
                .route_layer(middleware::api_key::scope_layer(scopes::WEBHOOKS_WRITE)),
        )
        .route(
            "/api/v1/webhooks/{id}",
            delete(webhook::delete_webhook)
                .route_layer(middleware::api_key::scope_layer(scopes::WEBHOOKS_WRITE)),
        )
        .route(
            "/api/v1/logs",
            get(logs::query_logs).route_layer(middleware::api_key::scope_layer(scopes::LOGS_READ)),
        )
        .merge(system_update::router())
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::api_key::require_api_key,
        ))
        .with_state(state.clone());

    // Admin API routes (JWT required)
    let admin_api = Router::new()
        .route("/api/v1/me", get(login::me))
        .route("/api/v1/users", post(login::create_user))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::require_auth,
        ))
        .with_state(state.clone());

    // Public routes (no auth required)
    let public_routes = Router::new()
        .route("/health", get(health::health))
        .route("/ready", get(health::ready))
        .route("/metrics", get(metrics_export::prometheus_metrics))
        .route("/install.sh", get(install::serve_install_script))
        .route("/install-hub.sh", get(install::serve_hub_install_script))
        .route("/sub/{token}", get(subscription::serve_subscription))
        .route("/sub/{token}/qr", get(subscription::serve_subscription_qr))
        .route("/api/v1/login", post(login::login))
        .with_state(state.clone());

    let cors_layer = build_cors_layer(hub_config);

    Router::new()
        .merge(protected_api)
        .merge(admin_api)
        .merge(public_routes)
        .fallback_service(static_service)
        .layer(TraceLayer::new_for_http())
        .layer(cors_layer)
}
