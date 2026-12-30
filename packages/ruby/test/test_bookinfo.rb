# Copyright the bookinfo contributors
# SPDX-License-Identifier: MIT

require "minitest/autorun"
require "socket"
require "bookinfo"

class TestBookinfo < Minitest::Test
  DUNE = {id: 5, language: "en", title: "Dune", cover: true}.freeze

  def serve(*replies, **options)
    server = TCPServer.new("127.0.0.1", 0)
    @paths = []
    @thread = Thread.new do
      replies.each do |status, body, headers|
        socket = server.accept
        @paths << socket.gets.split[1]
        nil until socket.gets.chomp.empty?
        body = JSON.generate(body) unless body.is_a?(String)
        lines = {"Content-Length" => body.bytesize, "Connection" => "close", "Retry-After" => 0}
        lines = lines.merge(headers || {}).map { |name, value| "#{name}: #{value}\r\n" }.join
        socket.write("HTTP/1.1 #{status} Reply\r\n#{lines}\r\n#{body}")
        socket.close
      end
    end
    Bookinfo::Client.new(base_url: "http://127.0.0.1:#{server.addr[1]}/", **options)
  end

  def teardown = @thread&.kill

  def test_calls_build_the_documented_url
    tag = {slug: "sci fi", label: "x", category: "genre", language: "en", work_count: 1}
    changes = {catalogue: "2026-12-23", total: 0, results: []}
    client = serve(
      *[[200, {results: []}]] * 9, [200, {results: [tag]}], [200, changes]
    )

    client.search("dune", tag: "sci fi", year_to: 1970, cover: false, language: nil)
    client.works([1, 2])
    client.catalogue("de", page: 2, sort: :rating)
    client.similar(4, limit: 3)
    client.find_works("ol:OL1W")
    client.editions(5, language: "de", cursor: 20)
    client.authors([1, 2])
    client.find_authors("ol:OL1A")
    assert_raises(Bookinfo::NotFoundError) { client.random(cover: false) }
    assert_equal "en", client.tag("sci fi").first.language
    assert_equal "2026-12-23", client.changes(Time.at(1766500000), limit: 250).catalogue

    assert_equal [
      "/api/v1/search?q=dune&tag=sci+fi&year_to=1970&cover=false",
      "/api/v1/works?ids=1%2C2",
      "/api/v1/search?q=&language=de&page=2&sort=rating",
      "/api/v1/recommend?ids=4&limit=3",
      "/api/v1/works?record=ol%3AOL1W",
      "/api/v1/works/5/editions?language=de&cursor=20",
      "/api/v1/authors?ids=1%2C2",
      "/api/v1/authors?record=ol%3AOL1A",
      "/api/v1/search?q=&cover=false&sort=random&limit=1",
      "/api/v1/tags?slug=sci+fi",
      "/api/v1/changes?since=1766500000&limit=250"
    ], @paths
  end

  def test_facts_build_the_documented_url
    facts = {kind: "work", id: 5, records: []}
    suspects = {checks: {birth_dates: 1}, total: 1, results: [], next: "20"}
    client = serve([200, facts], [200, facts], [200, {results: [facts]}], [200, suspects])

    client.facts(:work, 5, site: "goodreads")
    client.facts(:series, 5)
    assert_equal 5, client.find_facts("wikidata", :author, "Q1").first.id
    assert_equal "20", client.suspects(check: "birth_dates", cursor: "0").next

    assert_equal [
      "/api/v1/facts/work/5?site=goodreads",
      "/api/v1/facts/series/5",
      "/api/v1/facts?site=wikidata&kind=author&id=Q1",
      "/api/v1/facts/suspects?check=birth_dates&cursor=0"
    ], @paths
  end

  def test_page_addresses_name_their_language
    client = Bookinfo::Client.new
    author = Bookinfo::AuthorRef.new(id: 7, name: "Frank Herbert")
    series = Bookinfo::SeriesHit.new(id: 5, name: "Dune", language: "de", volumes: 6)

    assert_equal "https://shlf.bid/book/5/en", client.book_url(Bookinfo::Book.from(DUNE))
    assert_equal "https://shlf.bid/author/7/en", client.author_url(author)
    assert_equal "https://shlf.bid/author/7/de", client.author_url(author, language: "de")
    assert_equal "https://shlf.bid/series/5/de", client.series_url(series)
  end

  def test_lists_and_lookups_return_their_books
    match = {isbn: "9780441172719", book: DUNE}
    client = serve([200, {results: [match]}], [200, match])

    assert_equal "Dune", client.isbns(["0441172717"])["9780441172719"].title
    book = client.isbn("0441172717")
    assert_match %r{\Ahttp://127.+/book/5/en/640\.avif\z}, client.cover_url(book, width: 640)
    assert_nil client.cover_url(book.with(cover: false))
    cover = client.isbn_cover_url("0-441/1", width: 640)
    assert cover.end_with?("/api/v1/isbn/0-441%2F1/cover?width=640")
  end

  def test_isbns_are_checked_and_converted
    forms = {isbn: "9780306406157", isbn10: "0306406152"}
    client = serve(
      [200, {results: [], missing: [forms]}], [200, {results: [], missing: [], invalid: ["123"]}]
    )

    valid = Bookinfo::IsbnCheck.new(valid: true, isbn13: "9780306406157", isbn10: "0306406152")
    assert_equal valid, client.check_isbn("0-306-40615-2")
    refute client.check_isbn("123").valid
  end

  def test_omitted_fields_are_nil_or_empty_at_every_level
    work = serve([200, {**DUNE, editions: [{isbn: "1"}], surprise: 1}]).work(5)

    assert_nil work.series
    assert_nil work.year
    assert_empty work.awards
    assert_empty work.editions.first.formats
  end

  def test_old_ids_are_followed
    client = serve([301, "", {"Location" => "/api/v1/works/5?language=en"}], [200, DUNE])

    assert_equal 5, client.work(1, language: "en").id
    assert_equal "/api/v1/works/5?language=en", @paths.last
  end

  def test_failures_carry_status_and_code
    missing = {error: {code: "not_found", message: "nope"}}
    cases = [
      [404, missing, "not_found"], [400, "<html>", "http_error"],
      [304, "", "http_error"], [200, "<html>", "invalid_response"]
    ]
    cases.each do |status, body, code|
      error = assert_raises(Bookinfo::Error) { serve([status, body]).languages }

      assert_equal [status, code], [error.status, error.code]
    end
  end

  def test_each_failure_has_its_own_error
    errors = {
      400 => Bookinfo::InvalidParameterError, 404 => Bookinfo::NotFoundError,
      429 => Bookinfo::RateLimitError, 503 => Bookinfo::UnavailableError, 500 => Bookinfo::Error
    }
    errors.each do |status, expected|
      error = assert_raises(Bookinfo::Error) { serve([status, "<html>"], retries: 0).languages }

      assert_instance_of expected, error
    end
  end

  def test_temporary_failures_are_retried
    client = serve([503, ""], [429, ""], [200, {results: []}])

    assert_empty client.languages
    assert_equal 3, @paths.size
  end

  def test_cut_off_answers_are_retried
    client = serve([200, "{", {"Content-Length" => 99}], [200, {results: []}])
    client.define_singleton_method(:sleep) { |_| }

    assert_empty client.languages
    assert_equal 2, @paths.size
  end

  def test_unreachable_servers_raise_a_network_error
    client = Bookinfo::Client.new(base_url: "http://127.0.0.1:1", retries: 0)

    error = assert_raises(Bookinfo::NetworkError) { client.languages }
    assert_equal [0, "network_error"], [error.status, error.code]
  end

  def test_live_api_matches_the_models
    skip "set BOOKINFO_LIVE to call a real API" unless ENV["BOOKINFO_LIVE"]
    client = Bookinfo::Client.new(base_url: ENV["BOOKINFO_LIVE"])

    book = client.isbn("978-0-7475-3269-9")
    work = client.work(book.id)

    assert_equal "J. K. Rowling", client.author(work.authors.first.id).name
    assert_equal 2, client.series(work.series.id).works[1].position
    refute_empty client.tags
    refute_empty client.tag("fantasy")
    assert_equal 82563, client.find_works("ol:OL82563W").first.id
    assert_equal 2, client.editions(work.id, limit: 2).size
    assert client.random(tag: "fantasy").title
    assert client.changes(0).catalogue
    assert_equal "9780306406157", client.check_isbn("0-306-40615-2").isbn13
    refute_empty work.records

    record = client.facts(:author, work.authors.first.id).records.first
    refute_empty client.find_facts(record.site, :author, record.id)
    assert_equal 1, client.suspects(limit: 1).results.size
    assert_respond_to Bookinfo, :search
  end
end
