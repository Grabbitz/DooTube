cask "dootube" do
  version "0.10.4"
  sha256 "88fa4cb09358dd8d142e3fd44bf753f7df61d48235d8b71a0c144485e6065734"

  url "https://github.com/Grabbitz/DooTube/releases/download/v#{version}/DooTube.dmg"
  name "DooTube"
  desc "Native Mac app for YouTube and YouTube Music"
  homepage "https://github.com/Grabbitz/DooTube"

  depends_on arch: :arm64
  depends_on macos: ">= :sonoma"

  app "DooTube.app"

  zap trash: [
    "~/Library/Application Support/DooTube",
    "~/Library/Caches/com.dootube.app",
    "~/Library/Preferences/com.dootube.app.plist",
    "~/Library/Saved Application State/com.dootube.app.savedState",
  ]

  caveats <<~EOS
    DooTube is ad-hoc signed and not notarized, so macOS Gatekeeper blocks the first launch.
    Open System Settings → Privacy & Security and click Open Anyway, or run:
      xattr -dr com.apple.quarantine /Applications/DooTube.app
  EOS
end
