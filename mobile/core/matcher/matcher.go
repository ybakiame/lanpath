// Package matcher provides offline matching without starting a VPN or opening paths.
package matcher

import (
	"bytes"
	"context"
	"errors"

	"github.com/sagernet/sing-box/adapter"
	"github.com/sagernet/sing-box/common/srs"
	"github.com/sagernet/sing-box/option"
	"github.com/sagernet/sing-box/route/rule"
	"github.com/sagernet/sing/common/json"
	M "github.com/sagernet/sing/common/metadata"
)

// MatchRuleSet evaluates one local source or binary set. Errors are not misses.
func MatchRuleSet(data []byte, binary bool, target string) (matched bool, err error) {
	defer func() {
		if recover() != nil {
			matched = false
			err = errors.New("invalid rule set")
		}
	}()
	var set option.PlainRuleSetCompat
	if binary {
		set, err = srs.Read(bytes.NewReader(data), false)
	} else {
		set, err = json.UnmarshalExtended[option.PlainRuleSetCompat](data)
	}
	if err != nil {
		return false, err
	}
	plain, err := set.Upgrade()
	if err != nil {
		return false, err
	}
	var meta adapter.InboundContext
	if ip := M.ParseAddr(target); ip.IsValid() {
		meta.Destination = M.SocksaddrFrom(ip, 0)
	} else {
		meta.Domain = target
	}
	for _, item := range plain.Rules {
		r, err := rule.NewHeadlessRule(context.Background(), item)
		if err != nil {
			return false, err
		}
		if r.Match(&meta) {
			return true, nil
		}
	}
	return false, nil
}
