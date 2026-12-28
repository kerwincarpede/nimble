# Contributing to Nimble

Thanks for helping. Nimble is a small project with a few firm rules, so read this before you start.

## Report a problem or ask for a feature

- **Problems:** open an issue with **Report a problem**. Give your Nimble version, your system and, on Linux, X11 or Wayland and your desktop. Check [Troubleshooting](https://kerwincarpede.github.io/nimble/troubleshooting/) first.
- **Ideas:** open an issue with **Suggest an idea**. Say what you're trying to do, not only the setting you'd like.
- **Security problems:** don't open an issue. Follow [SECURITY.md](SECURITY.md).

## Before you write code

Open an issue, or comment on one, before you start anything bigger than a small fix, and wait for a reply. Nimble keeps a narrow scope, and a pull request for something that wasn't agreed may be closed even if it works.

Pull requests that are likely to be turned down:

- A change that works on only one system. Nimble runs on Windows, macOS and Linux (X11 and Wayland). Platform code sits behind `#[cfg(...)]` with a fallback for the others.
- Anything new that reaches the network without the user choosing it. Nimble already sends one small [usage summary](https://kerwincarpede.github.io/nimble/privacy/#usage-statistics) a day, which can be turned off. A change to it may only add values from a fixed list, never names, titles, commands, paths or keys. See the [Privacy page](https://kerwincarpede.github.io/nimble/privacy/).
- Changes to signing, the updater key or release secrets.
- Large refactors mixed into a feature or fix.

## Set up and check your change

[docs/development.md](docs/development.md) explains how to build and run Nimble. Read the standards for the part you change:

- Rust: [docs/standards/rust.md](docs/standards/rust.md)
- Frontend: [docs/standards/frontend.md](docs/standards/frontend.md)
- UI, motion and icons: [docs/standards/design.md](docs/standards/design.md)
- UI text and docs: [docs/standards/writing.md](docs/standards/writing.md)
- Tests: [docs/standards/testing.md](docs/standards/testing.md)

Start a bug fix with a failing test that shows the problem. Before you push, run every check from the repository root:

```sh
./build.sh check
```

CI runs them on Linux, runs Clippy and the Rust tests on Windows and macOS too, and runs the desktop tests on X11. A maintainer starts the CI run for contributors from outside the project.

## Open a pull request

- Branch from the latest `main` and keep one change per pull request.
- Title it with a Conventional Commits prefix and words a user would understand, such as `fix: Keep window positions on a second monitor`.
- Link the issue, list what changed, and say how you tested it and on which systems.
- Code, tests and docs ship together. Update the README or the docs site in `src/nimble-docs/` when what users see changes.

Every merge to `main` that changes more than docs is released to the Edge channel, so a pull request is merged only when it's ready for users.

## Licence

Nimble is under the [MIT License](LICENSE). By opening a pull request, you agree that your contribution is licensed under it too.
