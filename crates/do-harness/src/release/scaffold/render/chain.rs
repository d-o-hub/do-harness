//! The reliability chain the generated release workflow enforces (#682).
//!
//! The copy-and-adapt era lost this repository's incident tuition in every
//! adopter: a tag pushed before its proof, a Release created beside a registry
//! still catching up, a release that counted as finished with no consumer
//! able to install it. The generated `release.yml` therefore carries the
//! chain `plans/release-reliability.md` pays for: a preflight journal that
//! survives the failure it describes (#881), the registry wait between the
//! crates.io publication and the `GitHub` Release, a consumer-side check that
//! installs what was published, and a `release/verified/<tag>` receipt that
//! posts only when every channel ahead of it concluded.
//!
//! The jobs name no repository: every identity is a `GitHub` expression, and
//! the crate or package name each consumer step installs is derived from the
//! checkout at run time, so one generator stays correct in any repository.

use super::super::detect::{Detection, Ecosystem, PublishTarget};
use std::fmt::Write as _;

/// The step that installs the released binary, shared with the proposal
/// workflow: no do-harness checkout, no local build, and no pinned source
/// copy to keep in step with the tool.
const INSTALL_STEP: &str = "      - name: Install do-harness\n        run: |\n          set -eu\n          curl -fsSL https://raw.githubusercontent.com/d-o-hub/do-harness/main/scripts/install.sh \\\n            | bash\n";

/// The first job of the release: record the run's scope in a journal (#881).
///
/// Only the stage this job can prove is recorded, and it is recorded on a red
/// preflight too, so a later job's failure never erases what did happen. The
/// journal uploads with `always()`: the partial record is the artifact a
/// recovery run starts from.
#[must_use]
pub fn preflight_job() -> String {
    let mut out = String::new();
    out.push_str("  preflight:\n    name: record the release preflight\n    runs-on: ubuntu-latest\n    permissions:\n      contents: read\n    steps:\n      - name: Check out the tagged commit\n        uses: actions/checkout@v4\n");
    out.push_str(INSTALL_STEP);
    out.push_str("      - name: Record the preflight stage in the release journal\n        if: always()\n        env:\n          JOB_STATUS: ${{ job.status }}\n          RUN_ID: ${{ github.run_id }}\n          RUN_ATTEMPT: ${{ github.run_attempt }}\n        run: |\n");
    out.push_str("          set -euo pipefail\n          journal=.do-harness/release-journal.json\n          mkdir -p .do-harness\n          status=verified\n          reason=()\n");
    out.push_str("          if [ \"${JOB_STATUS}\" != \"success\" ]; then\n            status=failed\n            reason=(--reason \"the preflight job concluded ${JOB_STATUS}\")\n          fi\n");
    out.push_str("          do-harness release journal record \\\n            --file \"${journal}\" \\\n            --repository \"${GITHUB_REPOSITORY}\" \\\n            --tag \"${GITHUB_REF_NAME}\" \\\n            --sha \"${GITHUB_SHA}\" \\\n            --run \"${RUN_ID}\" \\\n            --attempt \"${RUN_ATTEMPT}\" \\\n            --mode tagged \\\n            --stage preflight \\\n            --status \"${status}\" \\\n            --evidence \"tag=${GITHUB_REF_NAME}\" \\\n            \"${reason[@]}\"\n");
    out.push_str("      - name: Upload the release journal\n        if: always()\n        uses: actions/upload-artifact@v4\n        with:\n          name: release-journal\n          path: .do-harness/release-journal.json\n          if-no-files-found: ignore\n          retention-days: 30\n");
    out
}

/// The step a crates.io publish job runs after `cargo publish`: the registry
/// must serve the version before anything downstream may treat it as
/// published. The sparse index is the authoritative visibility, and a
/// bounded wait is the delay the registry's propagation needs.
#[must_use]
pub fn registry_wait_step() -> String {
    let mut out =
        String::from("      - name: Wait until the registry serves the version\n        run: |\n");
    out.push_str("          set -euo pipefail\n          name=\"$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p[\"name\"] for p in json.load(sys.stdin)[\"packages\"] if p.get(\"publish\") is not False))')\"\n          version=\"${GITHUB_REF_NAME#v}\"\n");
    out.push_str("          case \"${#name}\" in\n            1|2|3) index=\"https://index.crates.io/${name}\" ;;\n            4) index=\"https://index.crates.io/4/${name}\" ;;\n            *) index=\"https://index.crates.io/${name:0:2}/${name:0:3}/${name}\" ;;\n          esac\n");
    out.push_str("          attempt=0\n          until curl -fsSL \"${index}\" | grep -q \"\\\"vers\\\":\\\"${version}\\\"\"; do\n            attempt=$((attempt + 1))\n            if [ \"${attempt}\" -ge 30 ]; then\n              echo \"FAIL: the registry does not serve ${name} ${version} yet\" >&2\n              exit 1\n            fi\n            sleep 10\n          done\n          echo \"the registry serves ${name} ${version}\"\n");
    out
}

/// The consumer-side check: install what was published, as a consumer would.
///
/// A release that no consumer can install is not finished, whatever the
/// publish jobs said — the lesson `plans/release-reliability.md` records from
/// a real partial release. Each step derives the package name from the
/// checkout at run time, so nothing here hardcodes the repository.
#[must_use]
pub fn consumer_check_job(detection: &Detection, needs: &str) -> String {
    let mut out = String::new();
    out.push_str(
        "  consumer-check:\n    name: verify the release from the consumer side\n    needs: [",
    );
    out.push_str(needs);
    out.push_str("]\n    runs-on: ubuntu-latest\n    permissions:\n      contents: read\n    steps:\n      - name: Check out the tagged commit\n        uses: actions/checkout@v4\n");
    if detection.publishes.contains(&PublishTarget::CratesIo) {
        out.push_str("      - name: Install the Rust toolchain\n        uses: dtolnay/rust-toolchain@stable\n");
        out.push_str("      - name: Add the crate from the registry\n        run: |\n          set -euo pipefail\n          name=\"$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p[\"name\"] for p in json.load(sys.stdin)[\"packages\"] if p.get(\"publish\") is not False))')\"\n          version=\"${GITHUB_REF_NAME#v}\"\n          dir=\"$(mktemp -d)\"\n          cargo init --lib --name consumer-check \"${dir}\"\n          cargo add \"${name}@${version}\" --manifest-path \"${dir}/Cargo.toml\"\n          cargo fetch --locked --manifest-path \"${dir}/Cargo.toml\"\n");
    }
    if detection.publishes.contains(&PublishTarget::GithubRelease) {
        out.push_str("      - name: Download the release assets\n        env:\n          GH_TOKEN: ${{ github.token }}\n        run: |\n          set -euo pipefail\n          mkdir -p dist-consumer\n          gh release download \"${GITHUB_REF_NAME}\" --dir dist-consumer\n          test -n \"$(find dist-consumer -type f -print -quit)\"\n");
    }
    if detection.publishes.contains(&PublishTarget::Npm) {
        out.push_str("      - name: Install the Node package\n        run: |\n          set -euo pipefail\n          name=\"$(node -p \"require('./package.json').name\")\"\n          version=\"${GITHUB_REF_NAME#v}\"\n          npm pack \"${name}@${version}\" --pack-destination \"$(mktemp -d)\"\n");
    }
    if detection.publishes.contains(&PublishTarget::PyPi) {
        out.push_str("      - name: Download the Python package\n        run: |\n          set -euo pipefail\n          name=\"$(python3 -c 'import tomllib; print(tomllib.load(open(\"pyproject.toml\",\"rb\"))[\"project\"][\"name\"])')\"\n          version=\"${GITHUB_REF_NAME#v}\"\n          python3 -m pip download \"${name}==${version}\" --no-deps -d \"$(mktemp -d)\"\n");
    }
    out
}

/// The receipt: post `release/verified/<tag>` only when everything ahead of it
/// concluded, and leave a journal that proves which stages ran.
///
/// The `needs` chain is the proof ordering: a partial publication skips this
/// job, so no receipt exists for a release a consumer could not finish. The
/// stage records mirror what the concluded jobs proved, so the uploaded
/// journal carries the whole chain, not only the preflight.
#[must_use]
pub fn receipt_job(detection: &Detection) -> String {
    let mut out = String::new();
    out.push_str("  receipt:\n    name: record the receipt and post the completion status\n    needs: [consumer-check]\n    runs-on: ubuntu-latest\n    permissions:\n      contents: read\n      statuses: write\n    steps:\n      - name: Check out the tagged commit\n        uses: actions/checkout@v4\n");
    out.push_str(INSTALL_STEP);
    out.push_str("      - name: Download the release journal\n        continue-on-error: true\n        uses: actions/download-artifact@v4\n        with:\n          name: release-journal\n          path: .do-harness\n");
    out.push_str(
        "      - name: Record the concluded stages in the release journal\n        env:\n",
    );
    if detection.ecosystems.contains(&Ecosystem::Rust) {
        out.push_str("          RESULT_BUILD: ${{ needs.build.result }}\n");
    }
    if detection.ecosystems.contains(&Ecosystem::Node) {
        out.push_str("          RESULT_BUILD_NODE: ${{ needs.build-node.result }}\n");
    }
    if detection.ecosystems.contains(&Ecosystem::Python) {
        out.push_str("          RESULT_BUILD_PYTHON: ${{ needs.build-python.result }}\n");
    }
    if detection.publishes.contains(&PublishTarget::CratesIo) {
        out.push_str("          RESULT_PUBLISH_CRATES_IO: ${{ needs.publish-crates-io.result }}\n");
    }
    if detection.publishes.contains(&PublishTarget::GithubRelease) {
        out.push_str(
            "          RESULT_PUBLISH_GITHUB_RELEASE: ${{ needs.publish-github-release.result }}\n",
        );
    }
    if detection.publishes.contains(&PublishTarget::Npm) {
        out.push_str("          RESULT_PUBLISH_NPM: ${{ needs.publish-npm.result }}\n");
    }
    out.push_str(
        "          RESULT_CONSUMER_CHECK: ${{ needs.consumer-check.result }}\n        run: |\n",
    );
    out.push_str("          set -euo pipefail\n          journal=.do-harness/release-journal.json\n          test -f \"${journal}\"\n          record() {\n            local stage=\"$1\" result=\"$2\" evidence=\"$3\"\n            local status=verified reason=()\n            if [ \"${result}\" != \"success\" ]; then\n              status=failed\n              reason=(--reason \"the ${stage} stage concluded ${result}\")\n            fi\n            do-harness release journal record \\\n              --file \"${journal}\" \\\n              --stage \"${stage}\" \\\n              --status \"${status}\" \\\n              --evidence \"${evidence}\" \\\n              \"${reason[@]}\"\n          }\n          skip() {\n            do-harness release journal record \\\n              --file \"${journal}\" \\\n              --stage \"$1\" \\\n              --status skipped \\\n              --reason \"this release publishes no $2 packages\"\n          }\n          build_result=success\n          if [ \"${RESULT_BUILD:-success}\" != \"success\" ] || [ \"${RESULT_BUILD_NODE:-success}\" != \"success\" ] || [ \"${RESULT_BUILD_PYTHON:-success}\" != \"success\" ]; then\n            build_result=failure\n          fi\n");
    let _ = writeln!(
        out,
        "          record build \"${{build_result}}\" \"targets={}\"\n          record tag-verification success \"tag_target=${{GITHUB_SHA}}\"",
        detection.targets.len().max(1)
    );
    if detection.publishes.contains(&PublishTarget::CratesIo) {
        out.push_str("          record crate-publication \"${RESULT_PUBLISH_CRATES_IO}\" \"registry=crates-io\"\n          record registry-check \"${RESULT_PUBLISH_CRATES_IO}\" \"registry=crates-io\"\n");
    } else {
        out.push_str(
            "          skip crate-publication crates.io\n          skip registry-check crates.io\n",
        );
    }
    if detection.publishes.contains(&PublishTarget::GithubRelease) {
        out.push_str("          record release-assets \"${RESULT_PUBLISH_GITHUB_RELEASE}\" \"channel=github-release\"\n");
    } else {
        out.push_str("          skip release-assets github-release\n");
    }
    if detection.publishes.contains(&PublishTarget::Npm) {
        out.push_str("          record npm-platform \"${RESULT_PUBLISH_NPM}\" \"channel=npm\"\n          record npm-meta \"${RESULT_PUBLISH_NPM}\" \"channel=npm\"\n");
    } else {
        out.push_str("          skip npm-platform npm\n          skip npm-meta npm\n");
    }
    out.push_str("          record consumer-check \"${RESULT_CONSUMER_CHECK}\" \"side=consumer\"\n          record receipt success \"context=release/verified\"\n");
    out.push_str("      - name: Upload the completed release journal\n        uses: actions/upload-artifact@v4\n        with:\n          name: release-journal-complete\n          path: .do-harness/release-journal.json\n          if-no-files-found: error\n          retention-days: 30\n");
    out.push_str("      - name: Post the completion receipt\n        env:\n          GH_TOKEN: ${{ github.token }}\n        run: |\n          set -euo pipefail\n          gh api \\\n            --method POST \\\n            \"repos/${GITHUB_REPOSITORY}/statuses/${GITHUB_SHA}\" \\\n            -f state=success \\\n            -f context=\"release/verified/${GITHUB_REF_NAME}\" \\\n            -f description=\"every publish channel verified from the consumer side\" \\\n            -f target_url=\"${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}/actions/runs/${GITHUB_RUN_ID}\"\n");
    out
}
