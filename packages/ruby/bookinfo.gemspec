# Copyright the bookinfo contributors
# SPDX-License-Identifier: MIT

require_relative "lib/bookinfo/version"

Gem::Specification.new do |spec|
  spec.name = "bookinfo"
  spec.version = Bookinfo::VERSION
  spec.authors = ["tn3w"]
  spec.summary = "Client for a free book API: books, authors, series and ISBNs"
  spec.homepage = "https://github.com/shelf-books/bookinfo"
  spec.license = "MIT"
  spec.required_ruby_version = ">= 3.3"
  spec.files = Dir["lib/**/*.rb", "README.md", "LICENSE"]
  spec.metadata = {
    "source_code_uri" => "#{spec.homepage}/tree/main/packages/ruby",
    "bug_tracker_uri" => "#{spec.homepage}/issues",
    "rubygems_mfa_required" => "true"
  }
end
