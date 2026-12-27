cask "dootube" do
  version "0.10.7"
  sha256 "c2c0797804ff63a613516950e28e76b4a96a3100e314cdf3c95d0eea6112afec"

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
