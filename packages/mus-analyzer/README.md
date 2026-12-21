# MUS Analyzer

スリザーリンク、フルループ、ヤジリン、へやわけの解答過程を一手ずつ表示し、各手の根拠になったルールと確定事項を確認できます。解析はブラウザ内の Web Worker で実行します。

## 開発

Node.js、pnpm、Rust、Emscripten が必要です。`emcc` を実行できるシェルで、`puzzle-webapp` のルートから以下を実行してください。

同じ親ディレクトリに [cspuz_core](https://github.com/semiexp/cspuz_core) を配置してください。ローカルでは `cspuz_core` の `975482cf` と Emscripten 6.0.12 でビルドを確認しています。

```sh
git -C ../cspuz_core submodule update --init --recursive
rustup target add wasm32-unknown-emscripten
pnpm install --frozen-lockfile
pnpm --filter mus-analyzer run build-solver
pnpm --filter mus-analyzer run dev
```

Vite が表示する URL を開き、解析したい問題の puzz.link URL を入力して「解析する」を押します。解析後は「次へ」「前へ」で解答過程を一手ずつ確認できます。

Rust のコードを変更したら `build-solver` を再実行してください。生成される `src/solver.js` には WASM が含まれます。本番用の `build` はソルバーも再ビルドします。

## 検証とビルド

```sh
pnpm --filter mus-analyzer run format-check
pnpm --filter mus-analyzer run lint
pnpm --filter mus-analyzer run test
pnpm --filter mus-analyzer run build
```

出力先は `packages/mus-analyzer/dist/` です。CLI、問題 JSON、探索方法については [ソルバーの README](solver/README.md) を参照してください。
