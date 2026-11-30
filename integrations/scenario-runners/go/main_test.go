package main

import (
	"encoding/json"
	"strings"
	"testing"
)

// sample is a real `go test -json` shape: package start/output events carry no
// Test field, and a failing test still asserts which branch it exercised.
const sample = `{"Action":"start","Package":"example/tasks"}
{"Action":"output","Package":"example/tasks","Output":"=== RUN   TestReject\n"}
{"Action":"output","Package":"example/tasks","Test":"TestReject","Output":"SCENARIO_BRANCH: reject\n"}
{"Action":"pass","Package":"example/tasks","Test":"TestReject","Elapsed":0}
{"Action":"output","Package":"example/tasks","Test":"TestAccept","Output":"SCENARIO_BRANCH: accept\n"}
{"Action":"fail","Package":"example/tasks","Test":"TestAccept","Elapsed":0}
{"Action":"output","Package":"example/other","Test":"TestReject","Output":"SCENARIO_BRANCH: accept\n"}
{"Action":"pass","Package":"example/other","Test":"TestReject","Elapsed":0}
{"Action":"output","Package":"example/tasks","Test":"TestSkip","Output":"SCENARIO_BRANCH: reject\n"}
{"Action":"skip","Package":"example/tasks","Test":"TestSkip","Elapsed":0}
{"Action":"output","Package":"example/tasks","Test":"TestNoMarker","Output":"no branch here\n"}
{"Action":"pass","Package":"example/tasks","Test":"TestNoMarker","Elapsed":0}
{"Action":"output","Package":"example/tasks","Output":"ok  \texample/tasks\t0.1s\n"}
{"Action":"pass","Package":"example/tasks","Elapsed":0.1}
`

func TestParseMapsTestsAndIgnoresPackageSummaries(t *testing.T) {
	ids, rows, err := parse(strings.NewReader(sample))
	if err != nil {
		t.Fatal(err)
	}
	// The package-level summary is not a row; the same test name in two packages
	// is two identities.
	want := []string{
		"example/other::TestReject",
		"example/tasks::TestAccept",
		"example/tasks::TestNoMarker",
		"example/tasks::TestReject",
		"example/tasks::TestSkip",
	}
	if strings.Join(ids, ",") != strings.Join(want, ",") {
		t.Fatalf("ids = %v, want %v", ids, want)
	}
	if got := rows["example/other::TestReject"].branch; got != "accept" {
		t.Fatalf("cross-package identity collapsed: branch = %q", got)
	}
	if got := rows["example/tasks::TestReject"]; got.branch != "reject" || got.outcome != "passed" {
		t.Fatalf("TestReject = %+v", got)
	}
	if got := rows["example/tasks::TestAccept"]; got.branch != "accept" || got.outcome != "failed" {
		t.Fatalf("a failing test keeps its asserted branch: %+v", got)
	}
	if got := rows["example/tasks::TestSkip"]; got.outcome != "skipped" {
		t.Fatalf("TestSkip = %+v", got)
	}
}

func TestReportOmitsRowsWithoutAnExplicitBranch(t *testing.T) {
	ids, rows, err := parse(strings.NewReader(sample))
	if err != nil {
		t.Fatal(err)
	}
	out := report(ids, rows)
	if strings.Contains(out, "TestNoMarker") {
		t.Fatalf("a test with no branch assertion must not become a row: %s", out)
	}
	if !strings.HasPrefix(out, "COVERAGE: {") {
		t.Fatalf("marker missing: %s", out)
	}
	var parsed struct {
		Schema int                 `json:"scenario_schema_version"`
		Tests  []map[string]string `json:"tests"`
	}
	if err := json.Unmarshal([]byte(strings.TrimPrefix(out, "COVERAGE: ")), &parsed); err != nil {
		t.Fatalf("report is not JSON: %v", err)
	}
	if parsed.Schema != 1 || len(parsed.Tests) != 4 {
		t.Fatalf("schema=%d rows=%d", parsed.Schema, len(parsed.Tests))
	}
}

func TestMalformedEventFailsClosed(t *testing.T) {
	if _, _, err := parse(strings.NewReader("{not json\n")); err == nil {
		t.Fatal("a malformed event must fail the adapter, not produce a partial report")
	}
}
