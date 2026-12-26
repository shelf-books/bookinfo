# Copyright the bookinfo contributors
# SPDX-License-Identifier: MIT

module Bookinfo
  # Defines an immutable value whose fields are read from a JSON object. A model
  # as default converts a nested object, a model in a list converts each entry,
  # and anything else is used when the answer leaves the field out.
  module Model
    def self.define(*required, **optional)
      Data.define(*required, *optional.keys) do
        define_singleton_method(:from) do |json|
          values = required.to_h { |name| [name, json.fetch(name)] }
          new(**values, **optional.to_h { |name, kind| [name, Model.read(json[name], kind)] })
        end
      end
    end

    def self.read(value, kind)
      case kind
      in [model] then (value || []).map { |entry| model.from(entry) }
      in Class then value && kind.from(value)
      else value.nil? ? kind : value
      end
    end
  end

  AuthorRef = Model.define(:id, :name)
  Stats = Model.define(:readers, :ratings, :editions, rating: nil)
  Text = Model.define(:language, :text)
  Tag = Model.define(:slug, :label)
  CatalogueTag = Model.define(:slug, :label, :category, :language, :work_count)
  Contributor = Model.define(:role, :name)
  Link = Model.define(:label, :url)
  Award = Model.define(:name, result: nil, year: nil)
  Adaptation = Model.define(:title, medium: nil, year: nil)
  RelatedWork = Model.define(:title, relation: nil)
  SeriesPlace = Model.define(:id, :name, :position, previous: nil, next: nil)
  Amount = Model.define(:amount, :currency)
  Record = Model.define(:source, :id, url: nil)
  Price = Model.define(:amount, :currency, :date)
  Offer = Model.define(:store, :url, country: nil, price: Price)
  LanguageTitle = Model.define(:language, :title)
  Language = Model.define(:language, :name, :work_count)
  IsbnCheck = Model.define(:valid, isbn13: nil, isbn10: nil)
  SeriesHit = Model.define(:id, :name, :language, :volumes)
  AuthorHit = Model.define(:id, :name, :work_count, born: nil, photo: false)
  Suggestion = Model.define(:kind, :id, :label, language: nil, author: nil, year: nil)

  Edition = Model.define(
    isbn: nil, year: nil, publisher: nil, formats: [].freeze, pages: nil,
    language: nil, translator: nil, narrator: nil, list_price: Amount,
    cover: nil, identifier: nil
  )

  BOOK = {subtitle: nil, authors: [AuthorRef], year: nil, cover: false, stats: Stats}.freeze
  private_constant :BOOK

  Book = Model.define(:id, :language, :title, **BOOK)
  Volume = Model.define(:id, :language, :title, :position, **BOOK)
  Series = Model.define(:id, :name, :language, works: [Volume])

  Work = Model.define(
    :id, :language, :title, **BOOK,
    languages: [LanguageTitle], description: Text, translated: false, descriptions: [Text],
    titles: [Text], original_title: nil, original_language: nil, first_published: nil,
    tags: [Tag], series: SeriesPlace, translators: [].freeze, contributors: [Contributor],
    records: [Record], isbns: [].freeze, editions: [Edition],
    form: nil, audience: nil, pages: nil, words: nil, narration: nil, pace: nil, settings: [].freeze,
    periods: [].freeze, characters: [].freeze, content_notes: [].freeze,
    adaptations: [Adaptation], related: [RelatedWork], awards: [Award], links: [Link],
    buy: [Offer]
  )

  Author = Model.define(
    :id, :name,
    work_count: nil, names: [].freeze, legal_name: nil, born: nil, died: nil,
    birth_date: nil, death_date: nil, birthplace: nil, deathplace: nil, bio: nil,
    translated: false, bios: [Text], photo: false, records: [Record],
    nationality: [].freeze, occupations: [].freeze, education: [].freeze,
    writing_languages: [].freeze, influences: [].freeze, movements: [].freeze,
    awards: [Award], links: [Link]
  )

  Change = Model.define(:kind, :id, :changed)
  Changes = Model.define(:catalogue, :total, results: [Change], next: nil)

  Fact = Model.define(:field, :value, :sites, detail: nil)
  SiteRecord = Model.define(:site, :id, :url, :fetched, facts: [Fact])
  Facts = Model.define(:kind, :id, records: [SiteRecord])
  Suspect = Model.define(:kind, :id, :check, :detail)
  Suspects = Model.define(:checks, :total, results: [Suspect], next: nil)
end
