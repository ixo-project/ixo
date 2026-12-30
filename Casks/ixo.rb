cask "ixo" do
  version "1.8.16"
  sha256 "cf5cb6e504395cf5430b9f6f30cadbb57bc59c30c22919ace6a79ea5c7ae7db8"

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
