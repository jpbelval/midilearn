APP_ID := org.midilearn.MidiLearn
PREFIX ?= /usr/local
CARGO ?= cargo
CARGO_FLAGS ?= --locked
CARGO_TARGET_DIR ?= target

.PHONY: all release install test
all: release

release:
	$(CARGO) build --target-dir "$(CARGO_TARGET_DIR)" --release $(CARGO_FLAGS)

install: release
	install -Dm755 "$(CARGO_TARGET_DIR)/release/midilearn" "$(DESTDIR)$(PREFIX)/bin/midilearn"
	install -Dm644 "data/$(APP_ID).desktop" "$(DESTDIR)$(PREFIX)/share/applications/$(APP_ID).desktop"
	install -Dm644 "data/$(APP_ID).metainfo.xml" "$(DESTDIR)$(PREFIX)/share/metainfo/$(APP_ID).metainfo.xml"
	install -Dm644 "data/$(APP_ID).svg" "$(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/$(APP_ID).svg"
	install -Dm644 assets/FluidR3-MIT.txt "$(DESTDIR)$(PREFIX)/share/licenses/midilearn/FluidR3-MIT.txt"
	install -Dm644 assets/Bravura-OFL.txt "$(DESTDIR)$(PREFIX)/share/licenses/midilearn/Bravura-OFL.txt"

test:
	$(CARGO) test $(CARGO_FLAGS)
