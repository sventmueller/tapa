# Entry points only; the build logic lives in xtask/src.
.DEFAULT_GOAL := help
.PHONY: help build run check-dictation selftest selftest-suite esctest ghostty-vt icon sweep lint check audit size coverage perf fuzz release release-notarized deploy

help: ## List the targets
	@awk 'BEGIN {FS = ":.*## "} /^[a-z-]+:.*## / {printf "  %-12s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build: ## Build the release app with dictation (whisper.cpp needs cmake) into target/release, signed ad hoc for this Mac
	cargo xtask bundle --release

run: ## Build the debug app into target/debug and open it; with assets/provisioning/debug.provisionprofile signed for iCloud
	cargo xtask run $(if $(wildcard assets/provisioning/debug.provisionprofile),--icloud)

selftest: ## Run STEPS (comma-separated steps, cargo xtask selftest --list) in the app; pictures in target/selftest
	cargo xtask selftest "$(STEPS)"

selftest-suite: ## Every scenario of xtask/scenarios (or ONLY=<name part>) in the debug app, which opens windows, so make check leaves it out; output in target/selftest-suite
	cargo xtask selftest-suite $(ONLY)

esctest: ## esctest in the app (or INCLUDE=<regex>): counts and failing tests
	cargo xtask esctest $(if $(INCLUDE),--include '$(INCLUDE)')

ghostty-vt: ## Build libghostty-vt (needs zig and network) for the comparison of ide-vt with Ghostty in Dango's ide-terminal-fuzz, which is skipped without it: Dango's make ghostty-vt
	$(MAKE) -C ../dango ghostty-vt

icon: ## Render assets/logo/app-icon.svg into resources/AppIcon.icns (needs resvg)
	cargo xtask icon

lint: ## The pinned compiler, formatting, the workspace-hack (E24), the dependency graph's bans, licenses and sources, clippy with warnings as errors, the files' and types' shape, unused dependencies and the interface texts
	cargo xtask toolchain
	cargo fmt --all --check
	cargo hakari generate --diff --quiet
	cargo hakari manage-deps --dry-run --quiet
	cargo deny --frozen check --hide-inclusion-graph bans licenses sources
	cargo clippy --workspace --all-targets -- -D warnings
	cargo clippy --workspace --all-targets --features tapa/selftest,ide-terminal/fuzzing,ide-process/fuzzing,ide-git/fuzzing,ide-ui-terminal/fuzzing,ide-suggest/fuzzing,ide-restore/fuzzing -- -D warnings
	cargo xtask structure
	cargo xtask strings

check-dictation: ## Clippy and the dictation tests of the app with dictation, in release as the bundle builds it (whisper.cpp with cmake); the crate's tests run in Dango's make check-dictation
	cargo clippy --release -p tapa --all-targets --features tapa/dictation -- -D warnings
	cargo clippy --release -p tapa --all-targets --features tapa/dictation,tapa/selftest -- -D warnings
	cargo test --release -p tapa --features tapa/dictation dictation::

sweep: ## Remove what no build read lately from the build folders shared by all workspaces; DRY=1 only reports
	cargo xtask sweep $(if $(DRY),--dry-run)

check: sweep lint ## sweep and lint, then all tests; needs no window and no network (modalkit's tests run in Dango, which vendors it)
	cargo test --workspace

audit: ## The RustSec advisories of every dependency with cargo-deny; needs the network
	cargo deny check --hide-inclusion-graph advisories

size: ## The distribution bundle's parts and each crate's code against perf/size-<arch>.json, for each processor (make release builds the bundles); size-accept takes the measurements as the new baselines
	cargo xtask size

coverage: ## Line coverage of the tests per crate into target/coverage/summary.md, with rustup's pinned toolchain; ARGS=--check fails below xtask/coverage-floors.toml, ARGS=--raise lifts the floors
	cargo xtask coverage $(ARGS)

perf: ## The bench of the plan's section 3 (E6) against the pinned Ghostty: spread, crate budgets, start and vtebench throughput of both; meaningful only on an idle Mac
	cargo xtask perf spread
	cargo xtask perf crates
	cargo xtask bundle --release
	cargo xtask perf start
	cargo xtask perf start ghostty
	cargo xtask perf throughput
	cargo xtask perf throughput ghostty

perf-suite: ## The r/CLI comparison (E26) of the release app, the pinned Ghostty and Alacritty, RUNS times each (20), into target/perf/suite/table.md; APPS= overrides the terminals, GATE=1 fails on a missed goal of the plan's section 3, BASELINE=1 renews the baseline; meaningful only on an idle Mac
	$(if $(APPS),,cargo xtask bundle --release)
	cargo xtask perf suite --runs $(or $(RUNS),20) $(if $(GATE),--gate) $(if $(BASELINE),--baseline) $(or $(APPS),tapa ghostty alacritty)

release: ## Dry run of the release with dictation: an app and a disk image for each processor, delta updates from the images in dist/, update feed and Cask in target/release-dry-run; sends nothing anywhere
	cargo xtask release

release-notarized: check audit ## The current version: Developer ID, notarized by Apple, into dist/; the version unchanged; also checks the advisories and the coverage floors
	cargo xtask coverage --check
	cargo xtask release --notarize

deploy: ## Notarize the next version, commit it in Cargo.toml, upload the draft, push main and its tag, then publish the release; runs on its own in the background and writes target/deploy.log; ARGS=--minor raises the minor version, ARGS=--major the major version, ARGS=--again publishes the current version anew (owner's word only)
	cargo xtask deploy --background $(ARGS)

fuzz: ## The fuzz targets of the parsers the app runs, which live with their crates in Dango (E204): Dango's make fuzz with them, FUZZ_SECONDS each (60 by default); make deploy runs it
	$(MAKE) -C ../dango fuzz ARGS="restore terminal scan graphics procargs git_refs git_files git_output git_config diff claude_stream codex_messages acp_messages opencode_events framing archive listing"
