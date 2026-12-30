.PHONY: install uninstall desktop desktop-deps desktop-check desktop-test real-desktop paid release run-fake-screen gen-types hooks stop e2e e2e-changed perf check-fast check-static check-full check check-all coverage test file-size web-check run

MAX_LINES ?= 500

# The long checks run at the lowest priority (this make, and so everything it starts): the person's host runs on this
# computer too. check-fast (before every commit) is left alone: it must be quick. $$PPID is this make.
ifneq (,$(filter check check-full check-all coverage,$(MAKECMDGOALS)))
LOWPRIO := $(shell ./scripts/lowprio.sh $$PPID)
endif

# Only what the change touches (scripts/changed.mjs); unclear or build/config change = everything.
check-fast:
	@./scripts/check-fast.sh

# The check-fast gates (no tests) on the whole repo.
check-static: file-size
	node scripts/check-i18n.mjs
	node scripts/check-tests.mjs
	node scripts/check-deps.mjs
	node scripts/check-loop-core.mjs
	node scripts/check-prompt-budget.mjs
	node scripts/check-invariants.mjs
	node scripts/check-tool-wrappers.mjs
	node scripts/check-web-rules.mjs
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --quiet -- -D warnings
	cd web && ../scripts/web-deps.sh && npm run --silent typecheck && npm run --silent lint && npm run --silent check-ui

# Every static gate and every unit test on the whole repo.
check-full: file-size web-check
	node scripts/check-i18n.mjs
	node scripts/check-tests.mjs
	node scripts/check-deps.mjs
	node scripts/check-loop-core.mjs
	node scripts/check-prompt-budget.mjs
	node scripts/check-invariants.mjs
	node scripts/check-tool-wrappers.mjs
	node scripts/check-web-rules.mjs
	node --test scripts/*.test.mjs
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --quiet -- -D warnings
	cargo test --workspace --quiet

check: check-full desktop-check desktop-test
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --quiet --keep-going
	cargo test --doc --workspace --quiet
	node scripts/check-unused-deps.mjs
	node scripts/check-fr.mjs

# Everything: full check, every e2e spec, coverage.
# property tests run many more cases here than in a plain cargo test (#689)
check-all: export PROPTEST_CASES = 1024
check-all: check
	cargo test --workspace -- --ignored '::real_' real_husky_ --skip real_desktop_
	./scripts/e2e.sh
	@$(MAKE) --no-print-directory real-desktop
	@$(MAKE) --no-print-directory coverage
	@./scripts/clean-scratch.sh

# The real desktop, with the free model (husky) and the scripted jobs (#585): notify-send, then the desktop lock. Paid ones: make paid.
real-desktop:
	./scripts/real-desktop.sh

# What costs money (Grok, and claude/codex/gemini on the person's subscription): only when the person asks.
paid:
	./scripts/paid-tests.sh

# Line coverage per crate and web, each >= 95% and >= scripts/coverage-floor.json.
coverage:
	@./scripts/coverage.sh

test:
	cargo test --workspace

web-check:
	cd web && ../scripts/web-deps.sh && npm run --silent typecheck && npm run --silent lint && npm run --silent check-ui && npm run --silent test

file-size:
	@git ls-files -co --exclude-standard '*.rs' '*.ts' '*.tsx' | xargs -r wc -l | awk -v m=$(MAX_LINES) '$$2 != "total" && $$1 > m { print "over " m " lines: " $$2; bad = 1 } END { exit bad }'

# One executable with the web page inside: the same file is the host and, on another computer, the hand (`anybot join`).
# the web page is built again only when its sources changed: a new web/dist makes the biggest crate (server) compile again
WEB_SOURCES := $(shell find web/src web/public web/sw -type f 2>/dev/null) web/index.html web/package.json web/package-lock.json web/vite.config.ts web/swPlugin.ts web/tsconfig.json web/scripts/compress.mjs
WEB_BUILT := target/web.built
$(WEB_BUILT): $(WEB_SOURCES)
	cd web && ../scripts/web-deps.sh && npm run build
	@mkdir -p target && touch $@

release: $(WEB_BUILT)
	cargo build --release -p anybot-app
	@echo "built: $(CURDIR)/target/release/anybot"

# The desktop shell (desktop/, its own cargo workspace, M6-6): a native window on the host's website.
# Mac: target/desktop/release/bundle/macos/AnyBot.app; Linux: target/desktop/release/anybot-desktop (+ anybot-host).
# tauri-cli comes prebuilt from npm (web/package.json, pinned): no minutes of compiling it the first time
TAURI ?= $(CURDIR)/web/node_modules/.bin/tauri
ifeq ($(shell uname),Darwin)
DESKTOP_BUNDLE := --bundles app
else
DESKTOP_BUNDLE := --no-bundle
endif

# Linux: the shell links the system's WebKit/GTK (cannot be built in): say what to install before building
desktop-deps:
ifneq ($(shell uname),Darwin)
	@pkg-config --exists webkit2gtk-4.1 javascriptcoregtk-4.1 libsoup-3.0 2>/dev/null || { \
	  echo "make desktop needs the system's WebKit/GTK development files. Install them once:"; \
	  echo "  Ubuntu/Debian: sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev"; \
	  echo "  Fedora:        sudo dnf install webkit2gtk4.1-devel libappindicator-gtk3-devel librsvg2-devel libxdo-devel"; \
	  echo "(make install works without them: AnyBot then opens in the browser)"; exit 1; }
endif

# Linux: build and install for this user; the app menu gets AnyBot, the host runs as a user service.
install:
	sh ./install.sh app

uninstall:
	sh ./install.sh --uninstall

# The host program goes beside the shell as anybot-host: with no AnyBot answering on this
# computer, the shell starts it, so the app works on its own (no other machine needed).
DESKTOP_OUT := $(CURDIR)/target/desktop/release
# where a Mac's build is put (make desktop MAC_APPS=<dir> to try it elsewhere)
MAC_APPS ?= /Applications
.PHONY: desktop-build
desktop-build: desktop-deps release
	cd desktop && $(TAURI) build $(DESKTOP_BUNDLE)
	install -m 755 target/release/anybot $(DESKTOP_OUT)/anybot-host
ifeq ($(shell uname),Darwin)
	install -m 755 target/release/anybot $(DESKTOP_OUT)/bundle/macos/AnyBot.app/Contents/MacOS/anybot-host
	# no developer certificate: signed ad hoc, the requirement set to the identifier (not the file's
	# hash), so the switches the user turned on in System Settings still count after a rebuild
	codesign --force -s - --identifier com.anybot.desktop.host -r='designated => identifier "com.anybot.desktop.host"' $(DESKTOP_OUT)/bundle/macos/AnyBot.app/Contents/MacOS/anybot-host
	codesign --force -s - --identifier com.anybot.desktop -r='designated => identifier "com.anybot.desktop"' $(DESKTOP_OUT)/bundle/macos/AnyBot.app
endif

desktop: desktop-build
ifeq ($(shell uname),Darwin)
	# put it in 應用程式 as "AnyBot" (an older AnyBot.app there is replaced; a leftover "AnyBot 2.app" removed); without
	# the rights to /Applications, in the user's own ~/Applications
	@apps="$(MAC_APPS)"; [ -w "$$apps" ] || { apps="$$HOME/Applications"; mkdir -p "$$apps"; }; \
	  rm -rf "$$apps/AnyBot.app.new" && ditto $(DESKTOP_OUT)/bundle/macos/AnyBot.app "$$apps/AnyBot.app.new" && \
	  rm -rf "$$apps/AnyBot.app" "$$apps/AnyBot 2.app" && mv "$$apps/AnyBot.app.new" "$$apps/AnyBot.app" && \
	  echo "== \"AnyBot\" is in $$apps: open it from Launchpad, Spotlight or Finder"
endif

# The repo's Rust gates on the shell (check-fast runs this when desktop/ changed).
desktop-check:
	cd desktop && cargo fmt --check && cargo clippy --all-targets --quiet -- -D warnings

desktop-test:
	cd desktop && cargo test --quiet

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
	ln -sf ../../scripts/commit-msg .git/hooks/commit-msg

stop:
	./scripts/stop.sh

# Write web/src/lib/generated/*.ts from the Rust types (a test fails when they are out of date).
gen-types:
	cargo run -q -p anybot-app --bin gen-types

.PHONY: package-mac
package-mac:
	@test "$$(uname)" = Darwin
	mkdir -p target/native
	$(MAKE) desktop-build
	sh scripts/native/mac.sh

.PHONY: package-deb package-deb-desktop package-rpm package-rpm-desktop
package-deb package-rpm:
	@test "$$(uname)" = Linux
	$(MAKE) release
	sh scripts/native/deb.sh server $(if $(findstring rpm,$@),rpm,deb)

package-deb-desktop package-rpm-desktop:
	@test "$$(uname)" = Linux
	$(MAKE) desktop-build
	sh scripts/native/deb.sh desktop $(if $(findstring rpm,$@),rpm,deb)
