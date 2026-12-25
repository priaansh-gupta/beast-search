# Homebrew formula template for priaansh-gupta/homebrew-search
# Place at: Formula/beast-search.rb
# After v0.4.0 GitHub Release is published, fill each REPLACE_WITH_SHA256_*
# from the matching *.sha256 release asset.
class BeastSearch < Formula
  desc "Zero-key, single-binary Rust web search, stealth TLS fetch, crawl, and MCP server"
  homepage "https://github.com/priaansh-gupta/beast-search"
  version "0.4.0"
  license "AGPL-3.0-only"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/priaansh-gupta/beast-search/releases/download/v#{version}/bs-aarch64-apple-darwin.tar.gz"
      sha256 "935bac57b3995726ce40344320423e69e8f32adebbf6716ed800d1eb307f144b"
    else
      url "https://github.com/priaansh-gupta/beast-search/releases/download/v#{version}/bs-x86_64-apple-darwin.tar.gz"
      sha256 "b04cadea0d6b5abb436c971f5b2b3e73d5764d55d06b4c399f1eae594c70c834"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/priaansh-gupta/beast-search/releases/download/v#{version}/bs-aarch64-unknown-linux-musl.tar.gz"
      sha256 "aa417c9ca954dc13127aa58c6e712b6abd7bc3a84ca4954cc5ba58e65e000ffd"
    else
      url "https://github.com/priaansh-gupta/beast-search/releases/download/v#{version}/bs-x86_64-unknown-linux-musl.tar.gz"
      sha256 "74d31d3acf608ca7e60d81fe0657482fd9f30aabab7c62efb04c85c9c559d8e4"
    end
  end

  def install
    bin.install "bs"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/bs --version")
  end
end
