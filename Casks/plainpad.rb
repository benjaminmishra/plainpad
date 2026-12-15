cask "plainpad" do
  version "0.3.0"
  # SHA-256 of PlainPad-v#{version}-macos-universal.zip from the release.
  sha256 "095cdc6586d0f159de6d931d8592805febd95cf7bd164eed8ffa27da9a347575"

  url "https://github.com/benjaminmishra/plainpad/releases/download/v#{version}/PlainPad-v#{version}-macos-universal.zip"
  name "PlainPad"
  desc "Minimal plaintext notes app with a SwiftUI interface and a Rust core"
  homepage "https://plainpad.benjaminmishra.dev"

  livecheck do
    url "https://github.com/benjaminmishra/plainpad/releases/latest"
    strategy :github_latest
  end

  depends_on macos: :monterey

  app "PlainPad.app"

  caveats <<~EOS
    PlainPad is ad-hoc signed and not notarized. On first launch, right-click
    PlainPad.app and choose Open, or run:
      xattr -cr /Applications/PlainPad.app
  EOS

  zap trash: [
    "~/Library/Application Support/PlainPad",
    "~/Library/Preferences/com.benjaminmishra.plainpad.plist",
    "~/Library/Saved Application State/com.benjaminmishra.plainpad.savedState",
  ]
end
