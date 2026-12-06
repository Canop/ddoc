[![AGPL-3.0][s2]][l2] [![Latest Version][s1]][l1] [![docs][s3]][l3] [![Chat on Miaou][s4]][l4]

[s1]: https://img.shields.io/crates/v/ddoc.svg
[l1]: https://crates.io/crates/ddoc

[s2]: https://img.shields.io/badge/license-AGPL--3.0-blue.svg
[l2]: LICENSE

[s3]: https://docs.rs/ddoc/badge.svg
[l3]: https://docs.rs/ddoc/

[s4]: https://miaou.dystroy.org/static/shields/room.svg
[l4]: https://miaou.dystroy.org/3


# ddoc

<!-- cradoc start -->

**ddoc** is a markdown based static site generator.

**Complete documentation at [https://dystroy.org/ddoc](https://dystroy.org/ddoc)**

## Usage overview

Create a directory, then move to it

```bash
mkdir website && cd website
```

Initialize the site:

```bash
ddoc --init
```

This creates:

- a `.gitignore` file, which eases inclusion of your site in a git managed project
- a `ddoc.hjson` file, holding the basic properties and navigation
- a `src` folder, for your markdown files, CSS style sheets and images
- a `plugins` folder, with default plugins

To build your site, run

```bash
ddoc
```

This updates a `site` directory, whose content can be sent to your server.

To test it locally, run

```bash
ddoc --serve
```

Then have a look at the [documentation](https://dystroy.org/ddoc/setup/) to improve your site.

<!-- cradoc end -->

