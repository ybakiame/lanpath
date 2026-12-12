package matcher

import (
	"bytes"
	"github.com/sagernet/sing-box/common/srs"
	"github.com/sagernet/sing-box/option"
	"github.com/sagernet/sing/common/json"
	"testing"
)

func TestOfflineMatch(t *testing.T) {
	source := []byte(`{"version":5,"rules":[{"domain_suffix":["kimi.com"]}]}`)
	set, err := json.UnmarshalExtended[option.PlainRuleSetCompat](source)
	if err != nil {
		t.Fatal(err)
	}
	plain, err := set.Upgrade()
	if err != nil {
		t.Fatal(err)
	}
	var buf bytes.Buffer
	if err := srs.Write(&buf, plain, 5); err != nil {
		t.Fatal(err)
	}
	for binary, data := range map[bool][]byte{false: source, true: buf.Bytes()} {
		for domain, want := range map[string]bool{"www.kimi.com": true, "notkimi.com": false} {
			got, err := MatchRuleSet(data, binary, domain)
			if err != nil || got != want {
				t.Fatalf("binary=%v domain=%s got=%v err=%v", binary, domain, got, err)
			}
		}
		if _, err := MatchRuleSet([]byte("bad"), binary, "www.kimi.com"); err == nil {
			t.Fatal("invalid set reported as a miss")
		}
	}
}
