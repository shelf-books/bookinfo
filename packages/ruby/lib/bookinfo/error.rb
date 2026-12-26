# Copyright the bookinfo contributors
# SPDX-License-Identifier: MIT

module Bookinfo
  # Raised for every failed request, mostly as one of the errors below.
  class Error < StandardError
    attr_reader :status, :code, :retry_after

    def initialize(status, code, message, retry_after: nil)
      super(message)
      @status = status
      @code = code
      @retry_after = retry_after
    end
  end

  class NotFoundError < Error; end

  class InvalidParameterError < Error; end

  class RateLimitError < Error; end

  class UnavailableError < Error; end

  class NetworkError < Error; end
end
