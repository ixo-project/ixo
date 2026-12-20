cask "ixo" do
  version "1.5.0"
  sha256 "2c11ca6b3a7805eb17c568f2f41b486c8b0cbc9aec32369b73044b3cc0a40260"

  url "https://github.com/ryhndastra/ixo/releases/download/v#{version}/Ixo-#{version}-macos-arm64.dmg"
  name "Ixo Browser"
  desc "Ultra-lightweight, privacy-first, GPU-accelerated native Rust web browser"
  homepage "https://github.com/ryhndastra/ixo"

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
