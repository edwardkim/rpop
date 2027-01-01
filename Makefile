.PHONY: wasm wasm-release test test-assets check-repo check-rust check-web inspect-assets stage-assets web-install dev build classroom pages

ORIGINAL := reference/Prince-of-Persia-Apple-II/01 POP Source
CLASSROOM_FILES := index.html classroom.css classroom.js rules.js art.js worksheet.html

wasm:
	wasm-pack build crates/pop-wasm --target web --out-dir ../../web/src/pkg --dev -- --locked

wasm-release:
	wasm-pack build crates/pop-wasm --target web --out-dir ../../web/src/pkg --release -- --locked

test:
	cargo test --workspace --locked
	@if test -d "$(ORIGINAL)"; then $(MAKE) test-assets; fi

test-assets:
	@skip=; if ! test -d "$(ORIGINAL)/Source"; then \
		echo "Skipping animation source comparison (Source/ absent)"; \
		skip="--skip sequences::"; \
	fi; \
	cargo test --locked -p pop-assets --test original_assets -- --include-ignored $$skip

check-repo:
	python3 scripts/check_repo.py

# Only the self-contained student files belong in the classroom handout.
classroom:
	mkdir -p target
	cd web/public/learn && python3 -m zipfile -c ../../../target/rpop-classroom.zip $(CLASSROOM_FILES)

check-rust:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --locked -- -D warnings

check-web: wasm
	cd web && npm run build -- --mode check

inspect-assets:
	cargo run --locked -p pop-assets

stage-assets:
	cargo run --locked -p pop-assets -- stage

web-install:
	cd web && npm ci

dev: wasm stage-assets
	cd web && npm run dev

build: wasm-release stage-assets
	cd web && npm run build

# Pages uses the reviewed PrinceJS files and never copies local web/dist or web/public.
pages: wasm-release
	cd web && npm run build -- --mode pages
	cargo run --locked -p pop-assets -- stage-pages "$(ORIGINAL)" web/dist-pages/assets third_party/princejs
	node scripts/prepare_audio.mjs
	mkdir -p web/dist-pages/learn
	cp $(addprefix web/public/learn/,$(CLASSROOM_FILES)) web/dist-pages/learn/
	node scripts/check_pages.mjs
