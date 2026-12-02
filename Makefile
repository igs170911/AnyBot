.PHONY: gen-types hooks stop e2e e2e-changed perf check-fast check-full check check-all coverage test file-size web-check run

MAX_LINES ?= 500

# Only what the change touches (scripts/changed.mjs); unclear or build/config change = everything.
check-fast:
	@./scripts/check-fast.sh

# Every check-fast gate on the whole repo.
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
	./scripts/e2e.sh
	@$(MAKE) --no-print-directory coverage

# Line coverage per crate and web, each >= 85% and >= scripts/coverage-floor.json.
coverage:
	@./scripts/coverage.sh

test:
	cargo test --workspace

web-check:
	cd web && { [ node_modules/.package-lock.json -nt package-lock.json ] || npm ci; } && npm run --silent typecheck && npm run --silent lint && npm run --silent tokens && npm run --silent test

file-size:
	@git ls-files -co --exclude-standard '*.rs' '*.ts' '*.tsx' | xargs -r wc -l | awk -v m=$(MAX_LINES) '$$2 != "total" && $$1 > m { print "over " m " lines: " $$2; bad = 1 } END { exit bad }'

run:
	cd web && { [ node_modules/.package-lock.json -nt package-lock.json ] || npm ci; } && npm run build
	cargo run -p anybot-app -- --data target/dev-data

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
