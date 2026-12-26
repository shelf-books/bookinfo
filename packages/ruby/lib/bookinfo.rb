# Copyright the bookinfo contributors
# SPDX-License-Identifier: MIT

require "forwardable"
require_relative "bookinfo/version"
require_relative "bookinfo/error"
require_relative "bookinfo/models"
require_relative "bookinfo/client"

# Client for the free book API of shlf.bid. Call the methods of Bookinfo::Client
# right on this module, or create a client to change its timeout or retries.
module Bookinfo
  @client = Client.new

  class << self
    extend Forwardable

    def_delegators :@client, *Client.public_instance_methods(false)
  end
end
