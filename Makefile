.PHONY: hooks stop e2e perf check-fast check test file-size web-check run

MAX_LINES ?= 500

check-fast: file-size web-check
	node scripts/check-i18n.mjs
	node scripts/check-tests.mjs
	node scripts/check-deps.mjs
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --quiet -- -D warnings
	cargo test --workspace --quiet

check: check-fast
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --quiet --keep-going
	cargo test --doc --workspace --quiet
	node scripts/check-unused-deps.mjs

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

perf:
	cargo test --release -p anybot-store -- --ignored --nocapture

hooks:
	ln -sf ../../scripts/pre-commit .git/hooks/pre-commit

stop:
	./scripts/stop.sh
