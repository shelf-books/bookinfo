# Copyright the bookinfo contributors
# SPDX-License-Identifier: MIT

require "json"
require "net/http"

module Bookinfo
  # Calls the API. Every method takes the options of its endpoint as keywords:
  #
  #   client.search("dune", tag: "science-fiction", year_to: 1970, limit: 5)
  class Client
    BASE_URL = "https://shlf.bid"
    HEADERS = {"User-Agent" => "bookinfo-ruby/#{VERSION}"}.freeze
    ERRORS = {
      400 => InvalidParameterError, 404 => NotFoundError, 429 => RateLimitError,
      502 => UnavailableError, 503 => UnavailableError, 504 => UnavailableError
    }.freeze
    MAX_RETRY_DELAY = 30
    MAX_REDIRECTS = 3
    NETWORK_ERRORS = [
      SystemCallError, SocketError, IOError, Timeout::Error, OpenSSL::SSL::SSLError,
      Net::ProtocolError, Net::HTTPBadResponse, Zlib::Error
    ].freeze
    private_constant :HEADERS, :ERRORS, :MAX_RETRY_DELAY, :MAX_REDIRECTS, :NETWORK_ERRORS

    def initialize(base_url: BASE_URL, timeout: 10, retries: 2)
      @base_url = base_url.chomp("/")
      @timeout = timeout
      @retries = retries
    end

    # Filters: language, author (id), tag, year_from, year_to, cover, limit, page,
    # cursor (how many books to skip, instead of page). Sort by :popular, :year, :newest,
    # :title, :rating or :random.
    def search(query = "", **options) = books("/search", q: query, **options)

    def suggest(query, **options) = list(Suggestion, "/suggest", q: query, **options)

    def work(id, language: nil) = Work.from(get("/works/#{id}", language:))

    def works(ids, language: nil) = books("/works", ids:, language:)

    # The books that an id of another site belongs to, like "ol:OL893414W".
    def find_works(record, language: nil) = books("/works", record:, language:)

    # Takes language, limit, page and cursor.
    def editions(id, **options) = list(Edition, "/works/#{id}/editions", **options)

    def similar(id, **options) = recommend([id], **options)

    def recommend(ids, **options) = books("/recommend", ids:, **options)

    def random(**filters)
      search(**filters, sort: :random, limit: 1).first ||
        raise(NotFoundError.new(404, "not_found", "No book matches"))
    end

    def isbn(isbn) = Book.from(get("/isbn/#{escape(isbn)}").fetch(:book))

    # Books by ISBN-13, without the ISBNs that are unknown or invalid.
    def isbns(isbns)
      matches = get("/isbn", isbns:).fetch(:results)
      matches.to_h { |match| [match.fetch(:isbn), Book.from(match.fetch(:book))] }
    end

    # Validates any ISBN and converts between ISBN-10 and ISBN-13.
    def check_isbn(isbn)
      found = get("/isbn", isbns: isbn).values_at(:results, :missing).flatten.first
      IsbnCheck.new(valid: !found.nil?, isbn13: found&.fetch(:isbn), isbn10: found&.dig(:isbn10))
    end

    def search_authors(query, **options) = list(AuthorHit, "/authors", q: query, **options)

    def authors(ids) = list(AuthorHit, "/authors", ids:)

    # The authors that an id of another site belongs to, like "ol:OL79034A".
    def find_authors(record) = list(AuthorHit, "/authors", record:)

    def author(id, language: nil) = Author.from(get("/authors/#{id}", language:))

    # Takes the options of search, but does not sort by :random.
    def author_works(id, **options) = books("/authors/#{id}/works", **options)

    def search_series(query, **options) = list(SeriesHit, "/series", q: query, **options)

    def series(id, language: nil) = Series.from(get("/series/#{id}", language:))

    # Most read books of a language, with the options of search.
    def catalogue(language, **options) = search(language:, **options)

    def tags(language: nil) = list(CatalogueTag, "/tags", language:)

    # A tag in every language, most used first.
    def tag(slug) = list(CatalogueTag, "/tags", slug:)

    def languages = list(Language, "/languages")

    # What readers corrected since a time. Takes limit, page and cursor.
    def changes(since, **options) = Changes.from(get("/changes", since: since.to_i, **options))

    # What book websites state about a :work, an :author or a :series.
    def facts(kind, id, site: nil) = Facts.from(get("/facts/#{kind}/#{id}", site:))

    # The entries that a book website's own id belongs to.
    def find_facts(site, kind, id) = list(Facts, "/facts", site:, kind:, id:)

    # Entries whose facts look wrong. Takes check, kind, limit and cursor, the next
    # of the previous answer.
    def suspects(**options) = Suspects.from(get("/facts/suspects", **options))

    # Addresses of the pages on shlf.bid.
    def book_url(book) = "#{@base_url}/book/#{book.id}/#{book.language}"

    def author_url(author, language: "en") = "#{@base_url}/author/#{author.id}/#{language}"

    def series_url(series) = "#{@base_url}/series/#{series.id}/#{series.language}"

    # Address of the AVIF cover in a width of 160, 320 or 640, nil without one.
    def cover_url(book, width: 320)
      "#{@base_url}/book/#{book.id}/#{book.language}/#{width}.avif" if book.cover
    end

    # Address that redirects to the cover of the book with an ISBN, 404 without one.
    def isbn_cover_url(isbn, width: 320)
      "#{@base_url}/api/v1/isbn/#{escape(isbn)}/cover?width=#{width}"
    end

    # Address of the AVIF photo in a width of 96 or 192, nil without one.
    def photo_url(author, width: 192)
      "#{@base_url}/author/#{author.id}/#{width}.avif" if author.photo
    end

    private

    def escape(text) = URI.encode_uri_component(text)

    def books(path, **) = list(Book, path, **)

    def list(model, path, **)
      get(path, **).fetch(:results).map { |entry| model.from(entry) }
    end

    def get(path, **parameters)
      query = parameters.compact.transform_values { |value| Array(value).join(",") }
      uri = URI("#{@base_url}/api/v1#{path}")
      uri.query = URI.encode_www_form(query) unless query.empty?
      JSON.parse(download(uri), symbolize_names: true)
    rescue JSON::ParserError => error
      raise Error.new(200, "invalid_response", error.message)
    end

    def download(uri)
      attempt = 0
      begin
        request(uri)
      rescue RateLimitError, UnavailableError, NetworkError => error
        raise if attempt >= @retries
        sleep((error.retry_after || 2**attempt).clamp(0, MAX_RETRY_DELAY))
        attempt += 1
        retry
      end
    end

    def request(uri, redirects = MAX_REDIRECTS)
      options = {
        use_ssl: uri.scheme == "https", open_timeout: @timeout, read_timeout: @timeout,
        max_retries: 0, ignore_eof: false
      }
      response = Net::HTTP.start(uri.hostname, uri.port, **options) do |http|
        http.get(uri, HEADERS)
      end

      case response
      when Net::HTTPSuccess then response.body.to_s
      when Net::HTTPRedirection
        raise failure(response) if redirects.zero? || !response["Location"]
        request(URI.join(uri, response["Location"]), redirects - 1)
      else raise failure(response)
      end
    rescue *NETWORK_ERRORS => error
      raise NetworkError.new(0, "network_error", error.message)
    end

    def failure(response)
      status = response.code.to_i
      kind = ERRORS.fetch(status, Error)
      retry_after = Integer(response["Retry-After"], exception: false)
      code, message = JSON.parse(response.body).fetch("error").values_at("code", "message")
      kind.new(status, code, message, retry_after:)
    rescue JSON::ParserError, KeyError, TypeError, NoMethodError
      kind.new(status, "http_error", response.message, retry_after:)
    end
  end
end
