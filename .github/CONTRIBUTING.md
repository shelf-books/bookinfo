# Contributing

Bug reports, ideas, code and clients for other languages are all welcome.

| You want to | Go to |
|---|---|
| Report a bug or share an idea | [Issues](https://github.com/shelf-books/bookinfo/issues) |
| Report a security problem | [SECURITY.md](SECURITY.md) |
| Correct a book | [shlf.bid/edit](https://shlf.bid/edit), no account needed |
| Add a client you wrote | [New client](https://github.com/shelf-books/bookinfo/issues/new?title=New%20client) |
| Change the code | [Setup](#setup), then [Workflow](#workflow) |

New here? Correcting a book needs no code. A small first change is a test for a call that has
none, or an issue marked
[good first issue](https://github.com/shelf-books/bookinfo/labels/good%20first%20issue).

## Who decides

[tn3w](https://github.com/tn3w) maintains bookinfo alone: reviews and merges changes,
publishes the releases and answers security reports. Decisions are made in the open, in
issues and pull requests, and anyone can argue for a different one there. Contributors write
code, report bugs and suggest clients; that needs no special access. Everyone follows the
[Code of Conduct](CODE_OF_CONDUCT.md).

## Setup

Each package in [`packages/`](../packages) stands alone, so you need only the tools of the
language you change:

| Package | Needs | Requests are in |
|---|---|---|
| `python` | [uv](https://docs.astral.sh/uv/) | `src/bookinfo/__init__.py` |
| `typescript` | Node.js 24 | `src/index.ts` |
| `go` | the current stable Go | `bookinfo.go` |
| `rust` | the current stable [Rust](https://rustup.rs) | `src/client.rs`, `src/http.rs` |
| `ruby` | Ruby 3.3 or newer, Bundler | `lib/bookinfo/client.rb` |
| `kotlin` | JDK 25, Gradle 9, [ktlint](https://github.com/pinterest/ktlint/releases) 1.8.0 | `BookInfo.kt` |

The types of the answers are in the file called `models` next to it.

## Workflow

1. For a large feature, open an issue first so we can agree on it.
2. Fork and branch off `main`. One topic per pull request.
3. Make the change. Every bug fix and every major new feature needs automated tests.
4. Run the checks in the folder of the package. Warnings fail them:

   | Package | Checks |
   |---|---|
   | `python` | `uv run ruff check && uv run ruff format && uv run pyright src && uv run pytest` |
   | `typescript` | `npm ci && npm run check && npm test` |
   | `go` | `gofmt -l . && go vet ./... && go test -race ./...` |
   | `rust` | `cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test` |
   | `ruby` | `bundle install && bundle exec rake` |
   | `kotlin` | `ktlint "src/**/*.kt" "*.kts" && gradle test` |

   The tests need no internet. Set `BOOKINFO_LIVE=https://shlf.bid` to run the one that calls
   the real API as well.

5. Update the README of the package if behaviour changed, and
   [CHANGELOG.md](../CHANGELOG.md) if its users notice it.
6. Open the pull request. Say what changed and how you tested it.

### Review

Pull requests from contributors are read line by line before they are merged. A change is
accepted when:

- it fits bookinfo, covers one topic and is no larger than needed
- a new call exists in every client, named the way its language does it
- it trusts nothing in an answer of the server
- new dependencies and workflow changes have a reason
- its tests fail without the change and pass with it
- all checks on GitHub pass

## Style

- The formatter and linter of each language decide: Ruff, Prettier, gofmt and `go vet`,
  rustfmt and Clippy, Standard, ktlint.
- Follow the surrounding code. Less code beats more code.
- Self-documenting names, early returns, shallow nesting, at most 90 characters per line.
- No comments that repeat the code.
- Every source file starts with the copyright and license lines the others have.

## Releases

Versions follow [Semantic Versioning](https://semver.org), separately for each package. The
maintainer raises the version in the code, in Ruby also in `Gemfile.lock` with `bundle lock`,
and moves the notes in the changelog under the date. A GitHub release tagged
`packages/<directory>/v<version>`, like `packages/python/v4.0.0`, then publishes the package.

## License

The code is under the [MIT license](../LICENSE), and so is what you contribute.
