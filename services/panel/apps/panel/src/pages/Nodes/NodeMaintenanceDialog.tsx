import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { controlNodeCore, getAgentUpdate, type CoreAction } from "../../api/nodes";
import type { Node } from "../../api/types";
import { CopyableSecret } from "../../components/ui";
import { Button } from "../../components/ui/button";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "../../components/ui/dialog";

export function NodeMaintenanceDialog({ node, onClose }: { node: Node; onClose: () => void }) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [confirm, setConfirm] = useState<CoreAction | null>(null);
  const online = node.status === "online";
  const running = node.core_statuses?.some((core) => core.core_type === "sing-box" && core.running);
  const update = useQuery({
    queryKey: ["nodes", node.id, "agent-update"],
    queryFn: () => getAgentUpdate(node.id),
    enabled: online,
  });
  const control = useMutation({
    mutationFn: (action: CoreAction) => controlNodeCore(node.id, action),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["nodes"] }),
  });

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {t("nodeMaintenance.title")} · {node.name}
          </DialogTitle>
        </DialogHeader>
        <section className="space-y-2">
          <h3 className="font-medium">{t("nodeMaintenance.current")}</h3>
          {online && update.isPending && <p>{t("common.loading")}</p>}
          {(!online || (!update.isPending && !update.data?.current)) && !update.isError && (
            <p>{t("nodeMaintenance.unknown")}</p>
          )}
          {online && update.data?.current && <p>{update.data.current}</p>}
          {(update.isError || update.data?.lookup_failed) && (
            <p>{t("nodeMaintenance.lookupError")}</p>
          )}
          {online && update.data?.latest && (
            <p>
              {t("nodeMaintenance.latest")} · {update.data.latest}
            </p>
          )}
          {online && update.data?.command && (
            <CopyableSecret label={t("nodeMaintenance.upgrade")} secret={update.data.command} />
          )}
          {online && update.data?.latest && !update.data.command && (
            <p>{t("nodeMaintenance.upToDate")}</p>
          )}
        </section>
        <section className="space-y-2 border-t border-border pt-3">
          <h3 className="font-medium">sing-box</h3>
          {confirm ? (
            <>
              <p>{t("nodeMaintenance.confirm")}</p>
              <div className="flex flex-wrap gap-2">
                <Button variant="outline" onClick={() => setConfirm(null)}>
                  {t("common.cancel")}
                </Button>
                <Button
                  variant={confirm === "stop" ? "destructive" : "default"}
                  disabled={!online}
                  onClick={() => {
                    control.mutate(confirm);
                    setConfirm(null);
                  }}
                >
                  {t("common.confirm")}
                </Button>
              </div>
            </>
          ) : (
            <div className="flex flex-wrap gap-2">
              <Button
                variant="outline"
                disabled={!online || control.isPending}
                onClick={() => setConfirm("apply")}
              >
                {t(running ? "nodeMaintenance.restart" : "nodeMaintenance.start")}
              </Button>
              <Button
                variant="destructive"
                disabled={!online || !running || control.isPending}
                onClick={() => setConfirm("stop")}
              >
                {t("nodeMaintenance.stop")}
              </Button>
            </div>
          )}
          {control.isSuccess && <output className="block">{t("nodeMaintenance.sent")}</output>}
          {control.isError && <p role="alert">{t("nodeMaintenance.failed")}</p>}
        </section>
        <section className="space-y-2 border-t border-border pt-3">
          <h3 className="font-medium">{t("nodeMaintenance.serviceHint")}</h3>
          <pre className="overflow-x-auto rounded-md bg-muted p-2 text-xs">
            {["start", "stop", "restart"]
              .map((action) => `sudo systemctl ${action} lanpath-panel-agent`)
              .join("\n")}
          </pre>
        </section>
      </DialogContent>
    </Dialog>
  );
}
