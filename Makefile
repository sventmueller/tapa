# Entry points only; the build logic lives in xtask/src.
.DEFAULT_GOAL := help
.PHONY: help build run check-dictation selftest esctest ghostty-vt icon sweep lint check audit coverage perf fuzz fuzz-parser release release-notarized deploy

help: ## List the targets
	@awk 'BEGIN {FS = ":.*## "} /^[a-z-]+:.*## / {printf "  %-12s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build: ## Build the release app with dictation (whisper.cpp needs cmake) into target/release, signed ad hoc for this Mac
	cargo xtask bundle --release

run: ## Build the debug app into target/debug and open it
	cargo xtask run

selftest: ## Run STEPS (comma-separated actions, type:, wait:, shot:) in the app; pictures in target/selftest
	cargo xtask selftest "$(STEPS)"

esctest: ## esctest in the app (or INCLUDE=<regex>): counts and failing tests
	cargo xtask esctest $(if $(INCLUDE),--include '$(INCLUDE)')

ghostty-vt: ## Build libghostty-vt (needs zig and network) for term-fuzz's comparison with Ghostty, which is skipped without it
	cargo xtask ghostty-vt

icon: ## Render assets/logo/app-icon.svg into resources/AppIcon.icns (needs resvg)
	cargo xtask icon

lint: ## The pinned compiler, formatting, the workspace-hack (E24), the dependency graph's bans, licenses and sources, clippy with warnings as errors, the files' and types' shape, unused dependencies and the interface texts
	cargo xtask toolchain
	cargo fmt --all --check
	cargo hakari generate --diff --quiet
	cargo hakari manage-deps --dry-run --quiet
	cargo deny --frozen check --hide-inclusion-graph bans licenses sources
	cargo clippy --workspace --all-targets -- -D warnings
	cargo clippy --workspace --all-targets --features tapa/selftest,term-session/fuzzing,term-process/fuzzing,term-claude/fuzzing,term-codex/fuzzing,term-opencode/fuzzing,term-acp/fuzzing,term-git/fuzzing,term-ui/fuzzing,term-suggest/fuzzing,term-project/fuzzing,term-restore/fuzzing -- -D warnings
	cargo xtask structure
	cargo xtask strings

check-dictation: ## Clippy and the tests of the app and term-ui-dictation with dictation, in release as the bundle builds it (whisper.cpp with cmake)
	cargo clippy --release -p tapa -p term-ui-dictation --all-targets --features tapa/dictation,term-ui-dictation/engine -- -D warnings
	cargo clippy --release -p tapa -p term-ui-dictation --all-targets --features tapa/dictation,tapa/selftest,term-ui-dictation/engine,term-ui-dictation/selftest -- -D warnings
	cargo test --release -p term-ui-dictation --features engine

sweep: ## Remove what no build read lately from the build folders shared by all workspaces; DRY=1 only reports
	cargo xtask sweep $(if $(DRY),--dry-run)

check: sweep lint ## sweep and lint, then all tests and those of the vendored modalkit; needs no window and no network
	cargo test --workspace
	CARGO_TARGET_DIR=target/modalkit cargo test --locked --manifest-path vendor/modalkit/Cargo.toml --lib

audit: ## The RustSec advisories of every dependency with cargo-deny; needs the network
	cargo deny check --hide-inclusion-graph advisories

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

release: ## Dry run of the release with dictation: universal app, disk image, delta updates from the images in dist/, update feed and Cask in target/release-dry-run; sends nothing anywhere
	cargo xtask release

release-notarized: check audit ## The current version: Developer ID, notarized by Apple, into dist/; the version unchanged; also checks the advisories and the coverage floors
	cargo xtask coverage --check
	cargo xtask release --notarize

deploy: ## Notarize the next version, commit it in Cargo.toml, upload the draft, push main and its tag, then publish the release; ARGS=--minor raises the minor version, ARGS=--major the major version, ARGS=--again publishes the current version anew (owner's word only)
	cargo xtask deploy $(ARGS)

# Every fuzz target as its folder in fuzz/ and its name; each starts from its corpus and its seeds.
FUZZ_TARGETS := term-session/scan term-session/procargs term-session/terminal term-session/graphics \
	term-process/framing term-claude/claude_stream term-codex/codex_messages term-opencode/opencode_events \
	term-acp/acp_messages term-git/git_output term-git/git_config term-ui/git_files term-suggest/git_refs \
	term-project/editorconfig term-project/ignore_rules term-restore/restore

fuzz: ## The fuzz targets with cargo-fuzz and the nightly it needs, FUZZ_SECONDS each (60 by default), at most 2 GB and 10 s an input each; the first crash stops it
	cd fuzz && for pair in $(FUZZ_TARGETS); do dir=$${pair%/*}; target=$${pair#*/}; mkdir -p $$dir/corpus/$$target && PATH="$$(dirname $$(rustup which --toolchain nightly cargo)):$$PATH" CARGO_BUILD_JOBS=2 cargo fuzz run --fuzz-dir $$dir $$target $$dir/corpus/$$target $$dir/seeds/$$target -- -max_total_time=$${FUZZ_SECONDS:-60} -rss_limit_mb=2048 -timeout=10 || exit 1; done

fuzz-parser: ## The parser and screen fuzzed for FUZZ_SECONDS (600 by default) with at most 2 GB, for CI to call (F183)
	cd fuzz && mkdir -p term-session/corpus/terminal && PATH="$$(dirname $$(rustup which --toolchain nightly cargo)):$$PATH" CARGO_BUILD_JOBS=2 cargo fuzz run --fuzz-dir term-session terminal term-session/corpus/terminal term-session/seeds/terminal -- -max_total_time=$${FUZZ_SECONDS:-600} -rss_limit_mb=2048 -timeout=10
