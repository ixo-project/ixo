cask "ixo" do
  version "1.8.9"
  sha256 "a6c38cde9ab1438f932b99784fa185b19f3b0f46c9e508b192d28eef8944d1be"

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
