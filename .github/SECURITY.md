# Security Policy

## Supported versions

The latest release of each package.

## Reporting a vulnerability

Report privately through
[GitHub Security Advisories](https://github.com/shelf-books/bookinfo/security/advisories/new).
Please do not open a public issue.

Include the package, its version, steps to reproduce and the impact you see. Expect a first
reply within seven days and a fix or a plan before any public disclosure.

## Scope

Relevant reports: an answer of a server that crashes a client or runs code, input that sends a
request to another server than the chosen one, and ways to publish a foreign package.
Problems of shlf.bid itself are welcome here too.

Wrong book data is not a security problem: [correct it](https://shlf.bid/edit) instead.

## What you can expect

- The clients only read. They need no account and no key, store nothing and send no more than
  your search, your options and a `User-Agent` with the version of the client, if the
  platform allows one.
- Requests go to `https://shlf.bid` with TLS, unless you choose another address.
- The Python, TypeScript, Go and Ruby clients have no dependencies. Rust uses `ureq` and
  `serde`, Kotlin uses OkHttp and the libraries of Kotlin.

The clients do not check what the texts mean: escape titles and descriptions before you show
them on a page, like any text from elsewhere.

## How the clients are protected

Everything that comes from outside is untrusted:

| From outside | What could go wrong | Protection |
|---|---|---|
| Answers of the server | Broken or crafted answers crash your program | They are parsed as JSON into fixed types, never run as code. Failures become one kind of error. The Go client is fuzzed on every change |
| Slow or failing servers | Your program hangs or floods the server | Time limits, two retries, and never more than 30 seconds between them |
| Connections | Someone reads or changes answers | HTTPS, with the certificate checks of each platform left on |
| ISBNs and searches of your users | Text changes the address of the request | They are encoded before they become part of it |
| Pull requests | Workflows that leak a token or publish a package | Their workflows can only read the repository and get no secrets. Actions are pinned to a commit |

The clients are written in memory-safe languages without unsafe code. CodeQL and Semgrep check
every change, and Dependabot reports vulnerable dependencies.

## Verify a release

Only the maintainer can create the release that publishes a package, and nobody can move or
delete its tag. PyPI, npm, crates.io and RubyGems accept packages directly from the publish
workflow, so there is no token to steal.

| Package | Check |
|---|---|
| Python | `uvx pypi-attestations verify pypi --repository https://github.com/shelf-books/bookinfo pypi:bookinfo-4.0.0-py3-none-any.whl` |
| TypeScript | `npm audit signatures` in a project that uses it |
| Go | `go` compares every download with the public checksum database |
| Kotlin | `gpg --verify` with the `.asc` file next to the package on Maven Central |

The key for Kotlin is on [keyserver.ubuntu.com](https://keyserver.ubuntu.com) and has this
fingerprint:

```
94E1 B273 BAB2 81D0 9CA6  3F22 DD2A 3D90 AF3A 4A4D
```

## Known limits

- Most clients do not limit the size of an answer. Choose only servers you trust.
- Redirects are followed, also to other servers.
- The Rust and Ruby packages carry no signature. Their registries record the checksum.
- The signing key for Kotlin is kept as an encrypted GitHub secret.
