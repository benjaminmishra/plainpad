APP_NAME := PlainPad
VERSION := $(shell tr -d '[:space:]' < VERSION)
ARCH := $(shell uname -m)
CORE_DIR := core
APP_DIR := app
DIST_DIR := dist
APP_BUNDLE := $(DIST_DIR)/$(APP_NAME).app
ZIP_NAME := $(APP_NAME)-v$(VERSION)-macos-$(ARCH).zip
ZIP_PATH := $(DIST_DIR)/$(ZIP_NAME)
SWIFT_BIN := $(APP_DIR)/.build/release/$(APP_NAME)

XCODE_DEVELOPER_DIR := /Applications/Xcode.app/Contents/Developer
ifneq ($(wildcard $(XCODE_DEVELOPER_DIR)),)
export DEVELOPER_DIR ?= $(XCODE_DEVELOPER_DIR)
endif

.PHONY: all core app bundle run open-app test test-core test-app package paths doctor clean

all: bundle

core:
	@echo "Building the Rust core..."
	cd $(CORE_DIR) && cargo build --release

app: core
	@echo "Building the SwiftUI app..."
	cd $(APP_DIR) && swift build -c release

bundle: app
	@echo "Assembling $(APP_BUNDLE)..."
	rm -rf "$(APP_BUNDLE)"
	mkdir -p "$(APP_BUNDLE)/Contents/MacOS" "$(APP_BUNDLE)/Contents/Resources"
	cp "$(SWIFT_BIN)" "$(APP_BUNDLE)/Contents/MacOS/$(APP_NAME)"
	sed "s/__VERSION__/$(VERSION)/g" $(APP_DIR)/Info.plist > "$(APP_BUNDLE)/Contents/Info.plist"
	cp assets/$(APP_NAME).icns "$(APP_BUNDLE)/Contents/Resources/$(APP_NAME).icns"
	codesign --force --deep --sign - "$(APP_BUNDLE)"

run: bundle
	"$(APP_BUNDLE)/Contents/MacOS/$(APP_NAME)"

open-app: bundle
	open "$(APP_BUNDLE)"

test: test-core test-app

test-core:
	cd $(CORE_DIR) && cargo test

test-app: core
	cd $(APP_DIR) && swift test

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
	@echo "release_base=$(APP_NAME)-v$(VERSION)-macos-$(ARCH)"

doctor:
	@printf "swift:   %s\n" "$$(swift --version 2>/dev/null | head -1 || echo missing)"
	@printf "cargo:   %s\n" "$$(cargo --version 2>/dev/null || echo missing)"
	@printf "rustc:   %s\n" "$$(rustc --version 2>/dev/null || echo missing)"
	@printf "xcode:   %s\n" "$$(xcode-select -p)"
	@printf "arch:    %s\n" "$(ARCH)"
	@printf "version: %s\n" "$(VERSION)"

clean:
	rm -rf "$(DIST_DIR)" "$(APP_DIR)/.build" "$(CORE_DIR)/target"
