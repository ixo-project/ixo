cask "ixo" do
  version "1.7.2"
  sha256 "b3b8e8126250f94d6cd559f646ec03041dfa55f8a733d5443a41ac2544e61b62"

  url "https://github.com/ixo-project/ixo/releases/download/v#{version}/Ixo-#{version}-macos-arm64.dmg"
  name "Ixo Browser"
  desc "Ultra-lightweight, privacy-first, GPU-accelerated native Rust web browser"
  homepage "https://github.com/ixo-project/ixo"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on arch: :arm64
  depends_on macos: ">= :ventura"

  app "Ixo.app"

  zap trash: [
    "~/Library/Application Support/ixo",
    "~/Library/Caches/ixo",
    "~/Library/Preferences/com.ixo.browser.plist",
    "~/Library/Saved Application State/com.ixo.browser.savedState",
  ]
end
