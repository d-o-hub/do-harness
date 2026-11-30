// Adapter: `go test -json` -> one `COVERAGE:` scenario report.
//
// It is an opt-in fixture, not a dependency: `do-harness.toml` in an adopting
// repository points one sensor at it when Go is part of that stack.
//
//	go test -json ./... | go run ./integrations/scenario-runners/go
//
// Contract:
//   - A row exists only for an event that carries BOTH `Package` and `Test`;
//     package-level summary and output events carry no `Test` and are ignored, so
//     a package's aggregate `pass` can never stand in for a test.
//   - The branch comes from the test's own assertion, printed as
//     `SCENARIO_BRANCH: accept` or `SCENARIO_BRANCH: reject`. It is never derived
//     from whether a test failed: a failing test proves nothing about which
//     branch it exercised. A test that passes without a marker emits no row, so
//     the scenario reads `not_run` rather than `passed`.
//   - The identity is `<package>::<test>`, which is unique per module and cannot
//     collide with a same-named test in another package.
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"sort"
	"strings"
)

// marker prefixes a branch assertion in a test's output.
const marker = "SCENARIO_BRANCH:"

// maxRows bounds the report, matching the harness's own limit.
const maxRows = 4096

type event struct {
	Action  string `json:"Action"`
	Package string `json:"Package"`
	Test    string `json:"Test"`
	Output  string `json:"Output"`
}

type row struct {
	branch  string
	outcome string
}

func mapOutcome(action string) string {
	switch action {
	case "pass":
		return "passed"
	case "skip":
		return "skipped"
	default:
		return "failed"
	}
}

// parse reads `go test -json` events and returns the report rows keyed by
// identity, in sorted order for a deterministic artifact.
func parse(input io.Reader) ([]string, map[string]row, error) {
	rows := map[string]row{}
	scanner := bufio.NewScanner(input)
	scanner.Buffer(make([]byte, 0, 64*1024), 1024*1024)
	for scanner.Scan() {
		line := strings.TrimSpace(scanner.Text())
		if line == "" {
			continue
		}
		var ev event
		if err := json.Unmarshal([]byte(line), &ev); err != nil {
			return nil, nil, fmt.Errorf("unmarshal %q: %w", line, err)
		}
		// Package summaries and package-level output carry no Test.
		if ev.Package == "" || ev.Test == "" {
			continue
		}
		id := ev.Package + "::" + ev.Test
		current := rows[id]
		if at := strings.Index(ev.Output, marker); at >= 0 {
			branch := strings.TrimSpace(ev.Output[at+len(marker):])
			if branch == "accept" || branch == "reject" {
				current.branch = branch
			}
		}
		if ev.Action == "pass" || ev.Action == "fail" || ev.Action == "skip" {
			current.outcome = mapOutcome(ev.Action)
		}
		rows[id] = current
	}
	if err := scanner.Err(); err != nil {
		return nil, nil, err
	}
	ids := make([]string, 0, len(rows))
	for id := range rows {
		ids = append(ids, id)
	}
	sort.Strings(ids)
	return ids, rows, nil
}

func report(ids []string, rows map[string]row) string {
	entries := make([]string, 0, len(ids))
	for _, id := range ids {
		entry := rows[id]
		// No branch assertion, or no terminal outcome: not a demonstrable row.
		if entry.branch == "" || entry.outcome == "" {
			continue
		}
		encoded, err := json.Marshal(map[string]string{
			"id":      id,
			"branch":  entry.branch,
			"outcome": entry.outcome,
		})
		if err != nil {
			continue
		}
		entries = append(entries, string(encoded))
	}
	if len(entries) > maxRows {
		entries = entries[:maxRows]
	}
	return `COVERAGE: {"scenario_schema_version":1,"tests":[` +
		strings.Join(entries, ",") + `]}`
}

func main() {
	ids, rows, err := parse(os.Stdin)
	if err != nil {
		fmt.Fprintln(os.Stderr, "scenario adapter:", err)
		os.Exit(1)
	}
	fmt.Println(report(ids, rows))
}
