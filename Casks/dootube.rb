cask "dootube" do
  version "0.10.1"
  sha256 "0d11f4ef4981fa6b402c8b971e0d891b3467c576e3dd28ffd58ae334f62d8f2e"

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
