cask "dootube" do
  version "0.10.0"
  sha256 "91eeb7bee8728d41d155539c52d1947182c922f71358b81053e9b5119ce81ee6"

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
    DooTube is ad-hoc signed and not notarized, so macOS Gatekeeper blocks the first launch
    unless installed with `--no-quarantine` or cleared manually:
      xattr -dr com.apple.quarantine /Applications/DooTube.app
  EOS
end
