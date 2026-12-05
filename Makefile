.PHONY: real-desktop real-acp release run-fake-screen gen-types hooks stop e2e e2e-changed perf check-fast check-static check-full check check-all coverage test file-size web-check run

MAX_LINES ?= 500

# Only what the change touches (scripts/changed.mjs); unclear or build/config change = everything.
check-fast:
	@./scripts/check-fast.sh

# The check-fast gates (no tests) on the whole repo.
check-static: file-size
	node scripts/check-i18n.mjs
	node scripts/check-tests.mjs
	node scripts/check-deps.mjs
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --quiet -- -D warnings
	cd web && ../scripts/web-deps.sh && npm run --silent typecheck && npm run --silent lint && npm run --silent check-ui

# Every static gate and every unit test on the whole repo.
check-full: file-size web-check
	node scripts/check-i18n.mjs
	node scripts/check-tests.mjs
	node scripts/check-deps.mjs
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --quiet -- -D warnings
	cargo test --workspace --quiet

check: check-full
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --quiet --keep-going
	cargo test --doc --workspace --quiet
	node scripts/check-unused-deps.mjs
	node scripts/check-fr.mjs

# Everything: full check, every e2e spec, coverage.
check-all: check
	cargo test --workspace -- --ignored '::real_' --skip real_desktop_ --skip real_acp_
	./scripts/e2e.sh
	@$(MAKE) --no-print-directory real-desktop real-acp
	@$(MAKE) --no-print-directory coverage
	@./scripts/clean-scratch.sh

# The real desktop, with a real model (husky, Grok) and the scripted jobs (#585): notify-send, then the desktop lock.
real-desktop:
	./scripts/real-desktop.sh

# The real external agents (claude, codex, gemini) on the person's own subscription: one short turn or two each.
real-acp:
	cargo test -p anybot-provider --test real_acp -- --include-ignored --test-threads=1

# Line coverage per crate and web, each >= 85% and >= scripts/coverage-floor.json.
coverage:
	@./scripts/coverage.sh

test:
	cargo test --workspace

web-check:
	cd web && ../scripts/web-deps.sh && npm run --silent typecheck && npm run --silent lint && npm run --silent check-ui && npm run --silent test

file-size:
	@git ls-files -co --exclude-standard '*.rs' '*.ts' '*.tsx' | xargs -r wc -l | awk -v m=$(MAX_LINES) '$$2 != "total" && $$1 > m { print "over " m " lines: " $$2; bad = 1 } END { exit bad }'

# One executable with the web page inside: the same file is the host and, on another computer, the hand (`anybot join`).
release:
	cd web && ../scripts/web-deps.sh && npm run build
	cargo build --release -p anybot-app
	@echo "built: $(CURDIR)/target/release/anybot"

run:
	cd web && ../scripts/web-deps.sh && npm run build
	cargo run -p anybot-app -- --data target/dev-data

# Like run, with a fake screen as this computer's screen (to try the screen live view without a real desktop driver).
run-fake-screen:
	cd web && ../scripts/web-deps.sh && npm run build
	mkdir -p target/dev-data && touch target/dev-data/fake-screen
	cargo run -p anybot-app --features fake-screen -- --data target/dev-data

e2e:
	./scripts/e2e.sh

e2e-changed:
	./scripts/e2e-changed.sh

perf:
	cargo test --release -p anybot-store -- --ignored --nocapture

hooks:
	ln -sf ../../scripts/pre-commit .git/hooks/pre-commit

stop:
	./scripts/stop.sh

# Write web/src/lib/generated/*.ts from the Rust types (a test fails when they are out of date).
gen-types:
	cargo run -q -p anybot-app --bin gen-types
