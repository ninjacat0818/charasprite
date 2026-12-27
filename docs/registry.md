# charasprite registry specification (draft)

How packages are archived, published, found and installed. What a package contains, and the rules for its versions, are in [`format.md`](format.md).

Archives (chapter 2) are implemented in `crates/package`, and `check` and `compat` (chapter 5) in `crates/package-cli`. The rest is not yet. charapack is part of the [Rune](https://github.com/runeengine/rune) ecosystem: its registry is built on the same library as Rune's registries and follows the rules of the mod registry (rmod), except where packages of characters need something else. Chapter 10 lists what differs and why.

## 1. Overview

| Part | Role |
|---|---|
| Archive | One version of a package in one file |
| Registry | Web server that checks, stores and serves archives. Anyone can host one |
| Index | For each package, its versions with what is needed to choose one |
| Lockfile | The exact packages that a project uses |
| Namespace | Owned by accounts. Only its owners can publish in it |

- Reading needs no account. Every change needs an API token.
- A published version is never replaced.
- A registry accepts only packages that pass the validation of `format.md`, with the same code that loads them.
- All packages of a project come from one registry, except local ones (chapter 6). A package can depend only on packages in the same registry.

## 2. Archives

An archive is a gzip-compressed tar with the extension `.charapack`, such as `alice-winter-clothes-1.2.0.charapack`. Its paths start at the folder of the package, so `chara-package.yaml` is at the top.

It contains only these files:

- `chara-package.yaml`
- The YAML files and drawings that `format.md` defines in `rigs/`, `views/`, `shapes/`, `components/` and `arts/`
- `README.md` and `LICENSE` at the top, both optional

The tool that makes the archive leaves out every other file, and lists what it left out.

### Making an archive

- Files are sorted by path. Times, owners and the operating system are not recorded, so the same tool makes the same bytes from the same files.
- Files are UTF-8 text with LF line endings. CRLF is converted to LF, so that a checkout on Windows gives the same package.

### Reading an archive

Archives come from anyone. The registry and the installer both refuse one that has any of these:

- An entry that is not a regular file, such as a link or a device
- A path that is absolute, contains `..`, appears twice, or differs from another only in case
- A path longer than 200 bytes, or with a part that Windows reserves, such as `con` or `nul.txt`
- A file not listed above, or one that is not UTF-8 or has a CR
- Data after the last file or after the end of the compressed part, which other tools could read as more files
- More than the limits

| Limit | Value (provisional) |
|---|---|
| Archive | 16 MiB |
| Total after decompression, headers included | 128 MiB |
| Number of files, size of each file, depth of folders | Same as when loading (`limits.rs` of the format crate) |

The total is counted while decompressing, and reading stops as soon as it is exceeded.

### Hashes

There are two, both SHA-256 in 64 lowercase hexadecimal digits.

| Hash | Of | Used for |
|---|---|---|
| `checksum` | The bytes of the archive | Checking a download before it is unpacked |
| `content_hash` | The files in it | Identifying the package in lockfiles, and checking the files in `packages/` |

`content_hash` is the hash of a list with one line per file, sorted by the bytes of the path: the SHA-256 of the file, two spaces, the path with `/`, and a line feed. It does not change if the package is compressed again in another way.

To check a folder, the list is made from the files that an archive of it would contain, with CRLF converted to LF. Git changing the line endings therefore does not count as a change.

## 3. Names and namespaces

IDs have the form given in `format.md`. A registry also requires the following of a new namespace or package:

- 1 to 64 characters, starting and ending with a letter or a digit
- Not a name that Windows reserves
- Not the same as an existing one when `-` and `_` are treated as equal. Packages are compared within their namespace

Publishing the first package in a namespace creates the namespace, and the publisher becomes its owner, as for a new mod in Rune. Names are never given back, so `charapack publish` stops when the namespace is new unless `--new-namespace` is given. A typing mistake therefore does not create one.

- Owners can publish and yank in the namespace, and add and remove owners. There are no other roles.
- A namespace always has at least one owner.
- Ownership applies to the whole namespace. There are no owners of single packages.
- A registry can reserve names, such as `charasprite`, `rune` and `example`. Their owners are set on the server.
- A namespace is not tied to the login of the same name. The first to publish in it gets it.
- Neither a namespace nor a package can be renamed or deleted, and its name is never given to someone else. Otherwise an ID in a character could come to mean another person's package.
- The registry does not verify who is behind a namespace.

## 4. Accounts and tokens

Accounts, signing in, tokens and their pages are those of `registry_core`, the library shared by Rune's registries, without changes. Its README describes them in full.

- A registry has no passwords. People sign in with WorkOS AuthKit, GitHub or any OpenID Connect provider. Someone hosting a registry chooses the providers. With none, accounts are made on the server with `token create`.
- The official registry signs in with the **Rune account**: the WorkOS environment that the official registries of Rune use. The same person therefore has the same identity (`workos:<client id>` and the WorkOS user ID) in all of them.
- Each registry still has its own accounts, tokens and logins. A login is chosen at the first sign-in to each registry, so the same login in two registries can be two people. Only the identity tells whether they are the same.

API tokens are made on the account page, `/account`.

- A token is random and starts with `rune_`, as in every registry of Rune, so that secret scanners need to know only one form. It works only in the registry that made it.
- It is shown once. The registry stores only its SHA-256.
- It has a name.
- It allows only the scopes chosen for it.
- `registry_core` can also give it an expiry date, and limit it to some packages, by their full IDs here. The account page does not offer these yet.
- A token never allows more than its account can do at that time.

| Scope | Allows |
|---|---|
| `publish_new` | Publishing the first version of a package, also in a new namespace |
| `publish_update` | Publishing another version of a package |
| `yank` | Yanking and unyanking |
| `change_owners` | Adding and removing owners of a namespace |

## 5. Publishing

Only the archive is sent. The registry reads the ID, version, dependencies and everything else from the `chara-package.yaml` in it, so that they cannot disagree.

The registry refuses the archive unless all of these hold:

1. The token has the scope, and its account is an owner of the namespace or the namespace is new.
2. The archive follows chapter 2, and the names follow chapter 3.
3. `license` of the package, and of each component and extra art that has one, is an SPDX expression of licenses that the registry accepts. They must allow anyone to redistribute the package.
4. For every entry in `dependencies`, the registry has a version that satisfies it, is not yanked, and is not removed.
5. The package passes the validation of `format.md` (chapter 10 there), including shadows, both with the newest and with the lowest versions of its dependencies (below).
6. The version is higher than every published version of the same series, including yanked ones. Older series can still get new versions.
7. The changes from the newest version of the series that is not yanked or removed are compatible (`compat`), by the rules of `format.md` for rigs and views (chapter 3 there), shapes and areas (chapter 5) and components and extra art (chapter 6).

Every problem found is returned, not only the first. `charapack publish --dry-run` makes the same checks locally, without a token, and shows the files that go into the archive, those left out, its size and both hashes. The registry repeats them, because it cannot trust the client.

The archive is stored before the version is recorded, so a version never points to a missing archive. The version is recorded only if the series has not changed since step 7. Otherwise the checks are made again, so that two uploads at the same time cannot both pass.

### Versions of dependencies to validate with

A package is validated twice, because projects can have any version from the lowest that satisfies `dependencies` to the newest.

| Set | How it is chosen |
|---|---|
| Newest | As `install` does without a lockfile (chapter 6) |
| Lowest | In the same way, but taking the lowest version that satisfies every requirement instead of the newest. If a requirement found later is higher, the version is raised to the lowest one that satisfies it |

- The lowest set includes yanked versions, because lockfiles can still name them, but not removed ones. If the exact version in `dependencies` does not exist, the next one in the series is taken.
- Both sets include the dependencies of dependencies.
- If the two sets are the same, validating once is enough.
- Versions between the two are not tried. What the lowest version has, later ones of the series keep, because changes are checked with `compat`.
- A problem says with which set it was found, and names the versions. One found only with the lowest set is usually fixed by raising a version in `dependencies`.

For example, `@charasprite/base` 1.3.0 adds the slot `belt`. A package that uses it with `"@charasprite/base": "1.0.0"` is valid with the newest set, but is refused because the slot does not exist in 1.0.0. With `"1.3.0"` it is accepted, and `install` raises the version in a project that is locked to 1.1.0.

### Commands

Authors of packages use the program `charapack`. It is separate from `chara`, which is for projects, so that a program that is given a token in CI does nothing else, and changes to drawing and installing do not affect it. No command is in both, except that each has a `check` for its own files.

| Command | |
|---|---|
| `check <folder>` | Validates a package with the dependencies next to it in `packages/`, and shows what is left out of the archive. Does not use the network, so it validates only with the versions that are there, and does not check what depends on the registry |
| `compat <old> <new>` | Checks that a version bump fits the changes between two folders. The dependencies next to `<new>` in `packages/` are needed only if art was removed for some poses, because the rig decides whether that is allowed |
| `publish <folder> [--dry-run] [--new-namespace]` | Checks and publishes |
| `yank`, `unyank <package>@<version>` | |
| `owner list`, `owner add`, `owner remove <namespace> [<login>...]` | Shows or changes the owners of a namespace |
| `login`, `logout` | Saves or forgets a token. `login` asks for one made at `<registry>/account`, and checks it before saving |

- The registry is given by `--registry`, then the environment variable `CHARAPACK_REGISTRY`, then the default registry. `RUNE_REGISTRY` is not used, because it names a registry of mods.
- The token is the environment variable `CHARAPACK_TOKEN`, which is for CI, or else the one saved by `login`. It cannot be given as an argument, because arguments can be seen by other programs and in logs.
- `login` saves tokens in `credentials.toml` of the Rune home folder (`$RUNE_HOME`, or `~/.rune`), the file that `scribe login` uses. Tokens are listed there by the URL of the registry, so those of different registries do not mix. A token is sent only to its own registry.
- Built programs are attached to GitHub Releases with their SHA-256, so that CI does not have to build them.

### Yanking

A version with a mistake can be **yanked**. It is no longer chosen for new installs, but stays in the index and can be downloaded, so lockfiles that name it keep working. A yank can be undone if newer versions of the series are compatible with that version.

The answer to a yank lists the packages that no longer have a version satisfying their `dependencies`. The yank is done anyway.

### Removal

Only whoever runs the registry can **remove** a version, with a command on the server, for reasons such as infringement of rights or malicious content. Its archive is deleted. The version stays in the index as `removed` with a short reason, and its number cannot be used again. Installing a lockfile that names it fails with that reason.

## 6. Installing

`chara install` puts what `charasprite.yaml` needs in `packages/`, where the library already reads it, and writes `charasprite-lock.yaml`. Loading a project never uses the network or the lockfile.

### Choosing versions

The packages needed are those in `dependencies` of the project, and in turn those in `dependencies` of each chosen version. Different series of a package are chosen separately (`format.md`, chapter 2).

1. Start from the versions in the lockfile.
2. Go through the packages needed. If one has no version yet, or its version is lower than something requires, choose the newest one of that series that is not yanked or removed and whose `format` the tool can read.
3. If the version chosen is still not enough, fail and say which package requires what.
4. Repeat from step 2 until nothing changes, and drop the packages that are no longer needed.

`dependencies` gives only a lowest version, and later versions of a series are compatible, so the newest one always serves everyone. No search over combinations is needed.

A locked version is kept while it is enough, even if a newer one is published or it is yanked. `update` chooses again as if it were not in the lockfile.

### Lockfile

```yaml
# charasprite-lock.yaml
# Generated by chara. Do not edit by hand.
version: 1  # version of the lockfile format
packages:
  - id: "@alice/my-hats"
    version: "0.1.0"
    source: local
  - id: "@alice/winter-clothes"
    version: "1.4.1"
    source: "registry+https://registry.example.com"
    content_hash: 6ee4d01132d13faddfa7c3348109faa9069c4e772ba5fd8b2f164b5627023517
  - id: "@charasprite/base"
    version: "1.3.0"
    source: "registry+https://registry.example.com"
    content_hash: 0f3c9a2be1d84c7795a6e2f01b8d3c64e7a95b20d1f86c43927be05a8d14f7c6
```

`source` has the same form as in `rune.lock`. All packages that are not local name the same registry.

It is sorted by ID and version, and is committed with the project. Committing `packages/` as well is optional: without it, `install` restores the same files.

### Files in `packages/`

- A download is checked against `checksum` before it is unpacked, and its files against `content_hash`.
- A package is unpacked next to its final place and then moved there, so that a failure does not leave half of one.
- Packages in `packages/` that did not come from a registry are **local**: ones being made or placed by hand. They are used for the dependencies they satisfy, and are never changed or removed.
- A local package that is used is in the lockfile with `source: local`, without a hash, because it is still being edited. If it is missing, such as in a clone of the project without it, `install` fails instead of taking a published version. To use the published one, `update` it after removing the local one.
- If the files of a locked package were edited, `install` stops and names them. `--force` replaces them.
- Archives are also kept by `content_hash` in `cache/charapack/` of the Rune home folder, and shared by all projects.

### Commands

| Command | |
|---|---|
| `install [--locked] [--offline]` | Installs what the project needs. `--locked` fails instead of changing the lockfile, for CI. `--offline` uses only the cache |
| `add <package>[@<version>]` | Adds to `dependencies`, with the newest version if none is given, and installs |
| `remove <package>` | The reverse of `add` |
| `update [<package>...]` | Moves to the newest versions of the same series |

These are commands of `chara`. They need no token.

- The registry is the one that the lockfile names. Without one, it is given by `--registry`, then the environment variable `CHARAPACK_REGISTRY`, then the default registry.
- An existing lockfile is moved to another registry only by `--registry`, not by the environment variable.

## 7. API

The paths and rules are those of the mod registry (`rmod_api`), with `packages` in place of `mods`. Bodies are JSON, except archives, which are sent and received as they are (`application/octet-stream`). Changes need `Authorization: Bearer <token>`.

| Method | Path | |
|---|---|---|
| `GET` | `/index/@{namespace}/{package}` | Index of the package |
| `GET` | `/api/v1/packages?q=&kind=&rig=&page=` | Search |
| `PUT` | `/api/v1/packages` | Publish an archive |
| `GET` | `/api/v1/packages/@{namespace}/{package}` | Details: description, owners, sizes, dates, publishers |
| `GET` | `/api/v1/packages/@{namespace}/{package}/{version}/download` | Archive |
| `PUT` | `/api/v1/packages/@{namespace}/{package}/{version}/yank` | |
| `PUT` | `/api/v1/packages/@{namespace}/{package}/{version}/unyank` | |
| `GET`, `PUT`, `DELETE` | `/api/v1/namespaces/@{namespace}/owners` | Show, add or remove owners. Changes send `{"logins": ["…"]}` |
| `GET` | `/api/v1/me` | Account of the token |

- The index is outside `/api/v1` so that it can also be served as static files, from a CDN or a mirror. It is cached briefly and checked again with its `ETag`. Archives never change, so they can be cached for long, but not forever, because a version can be removed.
- The index and downloads change as rarely as possible, because lockfiles and old projects depend on them. Changes to the rest can require a newer client.
- Clients send their name and version in `User-Agent`. A registry answers one that is too old with `client_too_old`.

### Index

```json
{
  "id": "@alice/winter-clothes",
  "versions": [
    {
      "version": "1.2.0",
      "format": 1,
      "dependencies": {"@charasprite/base": "1.0.0"},
      "checksum": "…",
      "content_hash": "…",
      "yanked": true
    },
    {"version": "1.3.0", "format": 1, "removed": "Infringes the rights of others"}
  ]
}
```

Versions are listed from the lowest. Fields that a client does not know are ignored, unlike in the YAML files, so that fields can be added.

### Errors

A failure answers with `{"code": "…", "message": "…", "problems": ["…"]}`, which is the form of Rune's registries with `problems` added. Clients act on `code`, because `message` is for people and can change. `problems` is present when there can be several. A client treats an unknown code as `other`.

| Code | |
|---|---|
| `bad_request` | The request is malformed |
| `unauthorized` | There is no valid token |
| `forbidden` | The token does not allow it, or its account does not own the namespace |
| `not_found` | The namespace, package or version does not exist |
| `invalid_package` | The archive or the package has problems |
| `incompatible` | The changes need a new series |
| `too_large` | Over a limit |
| `version_exists` | The version is not higher than those published |
| `name_taken` | The name exists, is reserved, or is too close to another |
| `removed` | Whoever runs the registry removed the version |
| `client_too_old` | The client must be updated |
| `rate_limited` | Too many requests |
| `internal` | The registry failed. Trying again may help |

## 8. Pages

- Signing in, accounts and tokens, which come from `registry_core`
- Searching, and browsing packages by kind of data and by rig
- A page for each package, with its versions, credits, licenses, dependencies and README

A package page also shows its components drawn by the registry with the renderer. Clothes and hair cannot be drawn alone, so they are shown on a default body and head for the rig. How to choose these is not decided. Images are made after publishing, and a failure there does not affect the version.

READMEs come from anyone, so scripts and raw HTML in them are not shown.

The pages use the header and style of `registry_core`, so that they look like those of the other registries.

## 9. Implementation

| Crate | Role | Depends on |
|---|---|---|
| `package` | Making and reading archives, hashes | `format`. No server, network or GUI |
| `charapack-api` | Types and paths of the API, like `rmod_api` | `package` |
| `charapack-client` | Calling the API, like `rmod_client` | `charapack-api` |
| `package-cli` | The program `charapack`. Not part of `package`, because `charapack-client` depends on that, and the server would get what only the program needs | `package`, `charapack-client`, `charasprite` |
| `install` | Choosing versions, lockfile, cache, `packages/`. Choosing is separate from input and output, so it can be tested alone | `charapack-client` |
| `charapack-registry` | Server, like `rmod_registry` | `charapack-api`, `charasprite`, `registry_core` of Rune |

`cli` and `gui` use `install`. Loading and rendering depend on none of these.

To check an upload, the server unpacks it into a temporary folder laid out like `packages/`, with its dependencies, and loads that with `charasprite`. This is the same code as in a project.

### Server

The server is made like `rmod_registry`, and adds only the store of packages, the checks of chapter 5 and the pages for browsing.

- `runeengine_registry_core` gives accounts, signing in, tokens, their pages, storage of archives, and the connection to SurrealDB with its migrations. It is not on crates.io, so it is used from Git at a fixed commit, and only by the server. Its API can change without notice, so moving to a newer commit is a change of its own.
- Versions, namespaces and owners are in SurrealDB, and archives in a separate store by `checksum`. Both have in-memory versions for tests. Back up both.
- By default the database is embedded and archives are in a folder, so hosting a registry needs only one program. A SurrealDB server can be used instead.
- The database is migrated at startup. A released migration is never edited, and a database newer than the program is refused.
- `serve` and `token create` have the options of `rmod_registry`, with the environment variables `CHARAPACK_REGISTRY_*` in place of `RMOD_REGISTRY_*`, such as `CHARAPACK_REGISTRY_PUBLIC_URL` and `CHARAPACK_REGISTRY_WORKOS_CLIENT_ID`. A container image is built in the same way.
- It speaks plain HTTP, behind a reverse proxy that serves HTTPS.
- Each registry has its own database, even if one host runs both this and Rune's.

`registry_core` needs no changes for this. What is useful to several registries, such as object storage, choosing the expiry date and packages of a token, limits on requests and a record of changes, is added there and not here.

### Changes needed in `format.md` and the format crate

An unknown field is an error, so new fields must be added before the first release of the format.

- An optional `description` and `repository` in `chara-package.yaml`, for searching and for package pages
- `license` must be an SPDX expression. The library accepts any text now, and only publishing needs to be strict

### Order

1. `package`: archives and hashes. `package-cli` with `check` and `compat`
2. `charapack-api`, and `charapack-registry` with accounts made on the server: publishing, index, downloads, yanking
3. `charapack-client`, and `login`, `publish` and `yank` in `package-cli`, with built programs for CI
4. `install`, tested against a registry started by the tests
5. Signing in with the Rune account, search and package pages, owners
6. Removal, reserved names and limits, then opening the official registry
7. Images on package pages, and installing from the GUI

`@charasprite/base` stays at 0.x until chapter 12 of `format.md` is settled, because other packages build on it.

### Not decided

- Address and hosting of the official registry
- Whether a login should be the same person in every official registry of Rune. `registry_core` keeps logins apart, so this would be decided there
- Which licenses it accepts, in particular those that forbid commercial use (NC) or changes (ND). A look recolors components and combines them, which ND may not allow
- Publishing from CI without a stored token (trusted publishing)

## 10. Relation to Rune

Based on `rmod`, `rmod_api`, `rmod_client`, `rmod_registry`, `registry_core`, `scribe` and `rune_manifest` at commit `0033d1d`. Where this document says nothing, the registry does what `rmod_registry` does.

### Used directly

- `registry_core`, by the server
- The Rune account, by the official registry
- The Rune home folder, with `credentials.toml`

### Taken as it is

- Reproducible archives that hold only known files, and a limit on the size after decompression
- Separate hashes of the archive and of its content
- Publishing only the archive, with everything read from the manifest in it
- Creating a name by publishing in it, which makes the publisher its owner
- Versions that are never replaced, and yanked ones that can still be downloaded
- Refusing names that differ only in `-` and `_`
- The paths of the API, the index outside `/api/v1`, and errors with codes
- Storing the archive before the record, and archives apart from the database
- A lockfile with sources and content hashes, which is kept even after a newer version or a yank
- One small crate for each part, and stores that can be replaced in tests

### Changed

| Rune | charasprite | Reason |
|---|---|---|
| Mod names are flat, and each mod has owners | Namespaces have owners | IDs already contain the namespace |
| Any new version number can be published | It must be higher than those of its series | Compatibility is checked against the newest one |
| The first problem is returned | All problems are returned, in `problems` | An author can fix many drawings at once |
| Versions are only yanked | They can also be removed by whoever runs the registry | Drawings can infringe the rights of others |
| Version requirements of SemVer | Lowest version in a series | Already defined by `format.md`. Choosing needs no solver |
| A dependency only has to exist | It must have a version that satisfies the requirement, and the package is validated with the lowest and the newest one | The data can be checked completely, unlike code |
| Compatibility between versions is left to authors | Checked when publishing | `compat` already does it |
| An archive has two files | It has many text files | A package is made of them. Rules for paths and line endings are added |
| Mods are in a store shared by projects | Packages are in the project, and only the cache is shared | The library reads `packages/`, and games can ship it |
| `install` prefers a stored version over a newer one in the registry | It always chooses the newest | The result does not depend on what the computer has |
| The lockfile is TOML, and has only mods declared by the project | It is YAML like the other files, and has every package needed | Packages depend on each other |
| `compat.rune` limits the versions of Rune | `format` is in the index | It is what decides whether a tool can read a package |

### Not taken

- Signing the index, which Rune does for its runtimes. Those are programs, and packages contain only data. Hashes show that a download matches the index, but do not protect against a registry that was taken over
- `path` dependencies. Local packages are placed in `packages/`, and are `source: local` in the lockfile
