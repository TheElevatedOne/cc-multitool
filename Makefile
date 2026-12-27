# cc-multitool: build, test and install.
#   make                 build the release binary
#   make test            run the tests
#   make roundtrip       install, change and remove everything in throwaway homes
#   make install         install to $(DESTDIR)$(PREFIX); run `make` first
PREFIX ?= /usr/local
DESTDIR ?=
CARGO ?= cargo

bin = target/release/cc-multitool
share = $(DESTDIR)$(PREFIX)/share

.PHONY: build test plugins roundtrip completions private install uninstall clean

build:
	$(CARGO) build --release --locked

test:
	$(CARGO) test --workspace --locked

roundtrip: build
	tests/roundtrip.sh $(bin)

# Lets Claude Code check the plugins of the catalogue and run their tests.
plugins:
	tests/plugins.sh

# Regenerate the completion scripts after changing the command line.
completions: build
	$(bin) completions bash > completions/cc-multitool.bash
	$(bin) completions zsh > completions/_cc-multitool
	$(bin) completions fish > completions/cc-multitool.fish

# Before publishing: looks for words that must stay on this computer. The list is a local file
# that is not in git, one word or path per line. The maintainer of an AUR package is public.
private:
	@if [ -f .claude/private-words ]; then \
		! git ls-files -co --exclude-standard -z | xargs -0 grep -nIiFf .claude/private-words -- \
			| grep -v '/PKGBUILD:1:# Maintainer: '; \
	else echo "no .claude/private-words, nothing checked"; fi

install:
	install -d $(DESTDIR)$(PREFIX)/bin $(share)/bash-completion/completions \
		$(share)/zsh/site-functions $(share)/fish/vendor_completions.d
	install -m755 $(bin) $(DESTDIR)$(PREFIX)/bin/cc-multitool
	install -m644 completions/cc-multitool.bash $(share)/bash-completion/completions/cc-multitool
	install -m644 completions/_cc-multitool $(share)/zsh/site-functions/_cc-multitool
	install -m644 completions/cc-multitool.fish $(share)/fish/vendor_completions.d/cc-multitool.fish

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/cc-multitool
	rm -f $(share)/bash-completion/completions/cc-multitool
	rm -f $(share)/zsh/site-functions/_cc-multitool
	rm -f $(share)/fish/vendor_completions.d/cc-multitool.fish

clean:
	$(CARGO) clean
