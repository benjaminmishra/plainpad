APP_NAME := PlainPad
VERSION := $(shell tr -d '[:space:]' < VERSION)
ARCH := $(shell uname -m)
UNIVERSAL ?= 0
ifeq ($(UNIVERSAL),1)
ARCH_LABEL := universal
SWIFT_ARCH_FLAGS := --arch arm64 --arch x86_64
else
ARCH_LABEL := $(ARCH)
SWIFT_ARCH_FLAGS :=
endif
CORE_DIR := core
APP_DIR := shells/macos
MIN_MACOS := $(shell sed -n 's/.*\.macOS(\.v\([0-9]*\)).*/\1.0/p' $(APP_DIR)/Package.swift)
ifeq ($(MIN_MACOS),)
$(error Could not read the macOS deployment target from $(APP_DIR)/Package.swift)
endif
SWIFT_BUILD := cd $(APP_DIR) && swift build -c release $(SWIFT_ARCH_FLAGS)
DIST_DIR := dist
APP_BUNDLE := $(DIST_DIR)/$(APP_NAME).app
APP_BINARY := $(APP_BUNDLE)/Contents/MacOS/$(APP_NAME)
ZIP_NAME := $(APP_NAME)-v$(VERSION)-macos-$(ARCH_LABEL).zip
ZIP_PATH := $(DIST_DIR)/$(ZIP_NAME)

XCODE_DEVELOPER_DIR := /Applications/Xcode.app/Contents/Developer
ifneq ($(wildcard $(XCODE_DEVELOPER_DIR)),)
export DEVELOPER_DIR ?= $(XCODE_DEVELOPER_DIR)
endif

.PHONY: all core app bundle run open-app test test-core test-app windows linux package paths version doctor clean

all: bundle

core:
	@echo "Building the Rust core..."
ifeq ($(UNIVERSAL),1)
	cd $(CORE_DIR) && cargo build --release --target aarch64-apple-darwin
	cd $(CORE_DIR) && cargo build --release --target x86_64-apple-darwin
	mkdir -p $(CORE_DIR)/target/release
	lipo -create \
		$(CORE_DIR)/target/aarch64-apple-darwin/release/libplainpad_core.a \
		$(CORE_DIR)/target/x86_64-apple-darwin/release/libplainpad_core.a \
		-output $(CORE_DIR)/target/release/libplainpad_core.a
else
	cd $(CORE_DIR) && cargo build --release
endif

app: core
	@echo "Building the SwiftUI app..."
	$(SWIFT_BUILD)

bundle: app
	@echo "Assembling $(APP_BUNDLE)..."
	rm -rf "$(APP_BUNDLE)"
	mkdir -p "$(APP_BUNDLE)/Contents/MacOS" "$(APP_BUNDLE)/Contents/Resources"
	cp "$$($(SWIFT_BUILD) --show-bin-path)/$(APP_NAME)" "$(APP_BINARY)"
	sed -e "s/__VERSION__/$(VERSION)/g" -e "s/__APP_NAME__/$(APP_NAME)/g" -e "s/__MIN_MACOS__/$(MIN_MACOS)/g" $(APP_DIR)/Info.plist > "$(APP_BUNDLE)/Contents/Info.plist"
	cp assets/$(APP_NAME).icns "$(APP_BUNDLE)/Contents/Resources/$(APP_NAME).icns"
	codesign --force --deep --sign - "$(APP_BUNDLE)"

run: bundle
	"$(APP_BINARY)"

open-app: bundle
	open "$(APP_BUNDLE)"

test: test-core test-app

test-core:
	cd $(CORE_DIR) && cargo test

test-app: core
	cd $(APP_DIR) && swift test

# Compiles the Win32 shell for Windows; linking an .exe needs a Windows host
# or toolchain, so this checks the code only.
windows:
	cd shells/windows && PATH="$$HOME/.cargo/bin:$$PATH" cargo check --target x86_64-pc-windows-msvc

# Builds the GTK 4 shell for Linux (requires libgtk-4-dev and pkg-config).
linux:
	cd shells/linux && PATH="$$HOME/.cargo/bin:$$PATH" cargo build --release

package: bundle
	@echo "Packaging $(ZIP_NAME)..."
	rm -f "$(ZIP_PATH)" "$(ZIP_PATH).sha256"
	ditto -c -k --sequesterRsrc --keepParent "$(APP_BUNDLE)" "$(ZIP_PATH)"
	cd $(DIST_DIR) && shasum -a 256 "$(ZIP_NAME)" > "$(ZIP_NAME).sha256"
	@printf "\n%s\n" "$(CURDIR)/$(ZIP_PATH)"

paths:
	@echo "root_dir=$(CURDIR)"
	@echo "app_bundle=$(CURDIR)/$(APP_BUNDLE)"
	@echo "zip_path=$(CURDIR)/$(ZIP_PATH)"

version:
	@echo $(VERSION)

doctor:
	@printf "swift:   %s\n" "$$(command -v swift >/dev/null 2>&1 && swift --version | head -1 || echo missing)"
	@printf "cargo:   %s\n" "$$(cargo --version 2>/dev/null || echo missing)"
	@printf "rustc:   %s\n" "$$(rustc --version 2>/dev/null || echo missing)"
	@printf "xcode:   %s\n" "$$(xcode-select -p 2>/dev/null || echo missing)"
	@printf "arch:    %s\n" "$(ARCH)"
	@printf "min_macos: %s\n" "$(MIN_MACOS)"
	@printf "version: %s\n" "$(VERSION)"

clean:
	rm -rf "$(DIST_DIR)" "$(APP_DIR)/.build" "$(CORE_DIR)/target" "shells/windows/target" "shells/linux/target"
