// The oracle's inputs: third-party files, each pinned to a commit, and files
// written for nishiki under inputs/.
// tests/oracle/SOURCES.md records each one's licence.
// Keep the two lists in step.
//
// The scripts read every third-party file from the nishiki-sources mirror,
// through sources.ts.
// Each URL here names a file and its commit; nothing fetches it at run time.

import asmCoverage from "./inputs/asm-coverage.asm" with { type: "text" };
import astroCoverage from "./inputs/astro-coverage.astro" with { type: "text" };
import batCoverage from "./inputs/bat-coverage.bat" with { type: "text" };
import bladeCoverage from "./inputs/blade-coverage.blade.php" with { type: "text" };
import bladeCoveragePhp from "./inputs/blade-coverage-php.blade.php" with { type: "text" };
import cCoverage from "./inputs/c-coverage.c" with { type: "text" };
import cmakeCoverage from "./inputs/cmake-coverage.cmake" with { type: "text" };
import coffeeCoverage from "./inputs/coffee-coverage.coffee" with { type: "text" };
import cppCoverage from "./inputs/cpp-coverage.cpp" with { type: "text" };
import csharpCoverage from "./inputs/csharp-coverage.cs" with { type: "text" };
import cssCharsetNoSpace from "./inputs/css-charset-no-space.css" with { type: "text" };
import cssCharsetUnclosed from "./inputs/css-charset-unclosed.css" with { type: "text" };
import commonLispCoverage from "./inputs/common-lisp-coverage.lisp" with { type: "text" };
import cssCharsetUnquoted from "./inputs/css-charset-unquoted.css" with { type: "text" };
import cssCoverage from "./inputs/css-coverage.css" with { type: "text" };
import csvCoverage from "./inputs/csv-coverage.csv" with { type: "text" };
import cueCoverage from "./inputs/cue-coverage.cue" with { type: "text" };
import dartCoverage from "./inputs/dart-coverage.dart" with { type: "text" };
import diffCoverage from "./inputs/diff-coverage.diff" with { type: "text" };
import dockerCoverage from "./inputs/docker-coverage.dockerfile" with { type: "text" };
import dotenvCoverage from "./inputs/dotenv-coverage.env" with { type: "text" };
import elixirCoverage from "./inputs/elixir-coverage.ex" with { type: "text" };
import elixirEmbedded from "./inputs/elixir-embedded.ex" with { type: "text" };
import erbCoverage from "./inputs/erb-coverage.erb" with { type: "text" };
import gdscriptCoverage from "./inputs/gdscript-coverage.gd" with { type: "text" };
import gitCommitCoverage from "./inputs/git-commit-coverage.gitcommit" with { type: "text" };
import gitRebaseCoverage from "./inputs/git-rebase-coverage.gitrebase" with { type: "text" };
import goCoverage from "./inputs/go-coverage.go" with { type: "text" };
import graphqlCoverage from "./inputs/graphql-coverage.graphql" with { type: "text" };
import graphqlInterpolation from "./inputs/graphql-interpolation.graphql" with { type: "text" };
import hackCoverage from "./inputs/hack-coverage.hack" with { type: "text" };
import hamlCoverage from "./inputs/haml-coverage.haml" with { type: "text" };
import hamlFilters from "./inputs/haml-filters.haml" with { type: "text" };
import hamlInvalidTags from "./inputs/haml-invalid-tags.haml" with { type: "text" };
import haskellCoverage from "./inputs/haskell-coverage.hs" with { type: "text" };
import hclCoverage from "./inputs/hcl-coverage.hcl" with { type: "text" };
import hlslCoverage from "./inputs/hlsl-coverage.hlsl" with { type: "text" };
import htmlCoverage from "./inputs/html-coverage.html" with { type: "text" };
import htmlDerivativeCoverage from "./inputs/html-derivative-coverage.html" with { type: "text" };
import htmlInvalidTags from "./inputs/html-invalid-tags.html" with { type: "text" };
import iniCoverage from "./inputs/ini-coverage.ini" with { type: "text" };
import javaCoverage from "./inputs/java-coverage.java" with { type: "text" };
import jinjaCoverage from "./inputs/jinja-coverage.jinja" with { type: "text" };
import jsonCoverage from "./inputs/json-coverage.json" with { type: "text" };
import json5Coverage from "./inputs/json5-coverage.json5" with { type: "text" };
import jsoncCoverage from "./inputs/jsonc-coverage.jsonc" with { type: "text" };
import jsonlCoverage from "./inputs/jsonl-coverage.jsonl" with { type: "text" };
import juliaCoverage from "./inputs/julia-coverage.jl" with { type: "text" };
import kdlCoverage from "./inputs/kdl-coverage.kdl" with { type: "text" };
import kotlinCoverage from "./inputs/kotlin-coverage.kt" with { type: "text" };
import latexCoverage from "./inputs/latex-coverage.tex" with { type: "text" };
import lessCoverage from "./inputs/less-coverage.less" with { type: "text" };
import logCoverage from "./inputs/log-coverage.log" with { type: "text" };
import luaCoverage from "./inputs/lua-coverage.lua" with { type: "text" };
import makeCoverage from "./inputs/make-coverage.mk" with { type: "text" };
import markdownCoverage from "./inputs/markdown-coverage.md" with { type: "text" };
import markdownInvalidTags from "./inputs/markdown-invalid-tags.md" with { type: "text" };
import markdownLessPop from "./inputs/markdown-less-pop.md" with { type: "text" };
import markdownPerlHeredocTags1 from "./inputs/markdown-perl-heredoc-tags-1.md" with { type: "text" };
import markdownPerlHeredocTags2 from "./inputs/markdown-perl-heredoc-tags-2.md" with { type: "text" };
import markdownPhpFence from "./inputs/markdown-php-fence.md" with { type: "text" };
import markdownVueFence from "./inputs/markdown-vue-fence.md" with { type: "text" };
import matlabCoverage from "./inputs/matlab-coverage.m" with { type: "text" };
import mermaidCoverage from "./inputs/mermaid-coverage.mmd" with { type: "text" };
import nixCoverage from "./inputs/nix-coverage.nix" with { type: "text" };
import nushellCoverage from "./inputs/nushell-coverage.nu" with { type: "text" };
import objectiveCCoverage from "./inputs/objective-c-coverage.m" with { type: "text" };
import objectiveCppCoverage from "./inputs/objective-cpp-coverage.mm" with { type: "text" };
import pascalCoverage from "./inputs/pascal-coverage.pas" with { type: "text" };
import perlCoverage from "./inputs/perl-coverage.pl" with { type: "text" };
import perlEmbedded from "./inputs/perl-embedded.pl" with { type: "text" };
import phpCoverage from "./inputs/php-coverage.php" with { type: "text" };
import phpEmbedded from "./inputs/php-embedded.php" with { type: "text" };
import postcssCoverage from "./inputs/postcss-coverage.pcss" with { type: "text" };
import powershellCoverage from "./inputs/powershell-coverage.ps1" with { type: "text" };
import protoCoverage from "./inputs/proto-coverage.proto" with { type: "text" };
import pythonCoverage from "./inputs/python-coverage.py" with { type: "text" };
import rCoverage from "./inputs/r-coverage.R" with { type: "text" };
import rubyCoverage from "./inputs/ruby-coverage.rb" with { type: "text" };
import rubyCppLuaHeredocs from "./inputs/ruby-cpp-lua-heredocs.rb" with { type: "text" };
import rubyEndHtml from "./inputs/ruby-end-html.rb" with { type: "text" };
import rubyHeredocs from "./inputs/ruby-heredocs.rb" with { type: "text" };
import rubyHtmlHeredocs from "./inputs/ruby-html-heredocs.rb" with { type: "text" };
import rubyJsHeredocs from "./inputs/ruby-js-heredocs.rb" with { type: "text" };
import rubyXmlHeredocs from "./inputs/ruby-xml-heredocs.rb" with { type: "text" };
import rubyYamlHeredocs from "./inputs/ruby-yaml-heredocs.rb" with { type: "text" };
import rustCoverage from "./inputs/rust-coverage.rs" with { type: "text" };
import scalaCoverage from "./inputs/scala-coverage.scala" with { type: "text" };
import sassCoverage from "./inputs/sass-coverage.sass" with { type: "text" };
import scssCoverage from "./inputs/scss-coverage.scss" with { type: "text" };
import shaderlabCoverage from "./inputs/shaderlab-coverage.shader" with { type: "text" };
import shellscriptCoverage from "./inputs/shellscript-coverage.sh" with { type: "text" };
import shellscriptUnicodeWords from "./inputs/shellscript-unicode-words.sh" with { type: "text" };
import sqlCoverage from "./inputs/sql-coverage.sql" with { type: "text" };
import sshConfigCoverage from "./inputs/ssh-config-coverage.sshconfig" with { type: "text" };
import svelteCaptureEnds from "./inputs/svelte-capture-ends.svelte" with { type: "text" };
import svelteCoffeeDollar from "./inputs/svelte-coffee-dollar.svelte" with { type: "text" };
import svelteCoverage from "./inputs/svelte-coverage.svelte" with { type: "text" };
import svelteDollarScript from "./inputs/svelte-dollar-script.svelte" with { type: "text" };
import svelteInvalidTags from "./inputs/svelte-invalid-tags.svelte" with { type: "text" };
import svelteLessPop from "./inputs/svelte-less-pop.svelte" with { type: "text" };
import svelteScriptClose from "./inputs/svelte-script-close.svelte" with { type: "text" };
import swiftCoverage from "./inputs/swift-coverage.swift" with { type: "text" };
import systemdCoverage from "./inputs/systemd-coverage.service" with { type: "text" };
import texCoverage from "./inputs/tex-coverage.tex" with { type: "text" };
import tomlCoverage from "./inputs/toml-coverage.toml" with { type: "text" };
import tsvCoverage from "./inputs/tsv-coverage.tsv" with { type: "text" };
import typescriptCoverage from "./inputs/typescript-coverage.ts" with { type: "text" };
import vueCoverage from "./inputs/vue-coverage.vue" with { type: "text" };
import vueCoverageBlocks from "./inputs/vue-coverage-blocks.vue" with { type: "text" };
import vbCoverage from "./inputs/vb-coverage.vb" with { type: "text" };
import vueLessPop from "./inputs/vue-less-pop.vue" with { type: "text" };
import vueMdOneLine from "./inputs/vue-md-one-line.vue" with { type: "text" };
import vueNestedComponents from "./inputs/vue-nested-components.vue" with { type: "text" };
import vueScriptClose from "./inputs/vue-script-close.vue" with { type: "text" };
import vueTsEndTag from "./inputs/vue-ts-end-tag.vue" with { type: "text" };
import xmlCoverage from "./inputs/xml-coverage.xml" with { type: "text" };
import xmlCoverageJspComment from "./inputs/xml-coverage-jsp-comment.xml" with { type: "text" };
import yamlCoverage from "./inputs/yaml-coverage.yaml" with { type: "text" };
import zigCoverage from "./inputs/zig-coverage.zig" with { type: "text" };

/** One source file the oracle tokenizes: a third-party file, read from the
 * mirror at its pinned `url`, or one written for nishiki under `inputs/`,
 * imported as `text`. */
export type Input = {
  /** Shiki's language id. */
  lang: string;
  /** The fixture's file name, without extension. */
  name: string;
} & ({ url: string } | { text: string });

const abseil =
  "https://raw.githubusercontent.com/abseil/abseil-cpp/1dc74f6f0aadd77ed263a34afa9af20c91fd35f8";
const aeson =
  "https://raw.githubusercontent.com/haskell/aeson/42190167dbe120578a06d67b13b4d96991b34e01";
const afnetworking =
  "https://raw.githubusercontent.com/AFNetworking/AFNetworking/d9f589cc2c1fe9d55eb5eea00558010afea7a41e";
const airflow =
  "https://raw.githubusercontent.com/apache/airflow/cfbd70b66d11f5d464eb9c0ba926dd34304e110d";
const alamofire =
  "https://raw.githubusercontent.com/Alamofire/Alamofire/6c2892ea5adb5a03fa81c510933dd782c5ddd9cb";
const angularComponents =
  "https://raw.githubusercontent.com/angular/components/6b8d6a47693cf9c862c46919e5de8982fa3fd417";
const ant = "https://raw.githubusercontent.com/apache/ant/dbb01a2d528568b1d7ba0c2d84e533577f7f0876";
const antd =
  "https://raw.githubusercontent.com/ant-design/ant-design/7c060247516925f48175d7f29cd43b626632665e";
const argumentParser =
  "https://raw.githubusercontent.com/apple/swift-argument-parser/38ca4eceb349155836701b88da3e0986eb9d1e1c";
const aspnetcore =
  "https://raw.githubusercontent.com/dotnet/aspnetcore/cd236906b73c6540703e51fa583d55de091ae047";
const astro =
  "https://raw.githubusercontent.com/withastro/astro/ff1e2fb2f908d637e6b60a293c26db552c88f562";
const axios =
  "https://raw.githubusercontent.com/axios/axios/7324e94d8a7b5156a4baf3c86c8b5daa242daee3";
const batsCore =
  "https://raw.githubusercontent.com/bats-core/bats-core/48d8d75a836fb322cf98bd305e2db5a84c1be419";
const benchmark =
  "https://raw.githubusercontent.com/google/benchmark/1813ad9c3a828cee126f399739443c329e75bc79";
const betterObjcpp =
  "https://raw.githubusercontent.com/jeff-hykin/better-objcpp-syntax/5a7eb15eee382dd5aa388bc04fdb60a0d2128e14";
const black =
  "https://raw.githubusercontent.com/psf/black/945d902bef347d2e7e1d26897aa89a9c177fb535";
const blake3 =
  "https://raw.githubusercontent.com/BLAKE3-team/BLAKE3/f55849f89cd85083c1c9daa2c5de20766f309c00";
const book =
  "https://raw.githubusercontent.com/rust-lang/book/2771df165f092a4fbb9f46b5b2e7450f19010adb";
const bootstrap =
  "https://raw.githubusercontent.com/twbs/bootstrap/2871f2a55ccf18af64045b8fc37529391b285900";
const bootstrap3 =
  "https://raw.githubusercontent.com/twbs/bootstrap/68b0d231a13201eb14acd3dc84e51543d16e5f7e";
const buildx =
  "https://raw.githubusercontent.com/docker/buildx/6997c2578c3fb0ac66e883ceaa535aae90c1ee3d";
const bulma =
  "https://raw.githubusercontent.com/jgthms/bulma/c5cd04baf0258cfcc77b4e8610488a0d439effa2";
// Bulma 0.9.4, the last release written in Sass's indented syntax.
const bulmaSass =
  "https://raw.githubusercontent.com/jgthms/bulma/3e00a8e6d0d0e566d507328f0185ef84854effba";
const burntsushiToml =
  "https://raw.githubusercontent.com/BurntSushi/toml/d733fc535e4a9f3c454e421a87b90ade5d49bf31";
const cargo =
  "https://raw.githubusercontent.com/rust-lang/cargo/6238f6fd61bffc158aabeb77b779fc16d6e7b5fc";
const catch2 =
  "https://raw.githubusercontent.com/catchorg/Catch2/a1a991fee5f217b40035cb2f8ebc83864d66408d";
const chebfun =
  "https://raw.githubusercontent.com/chebfun/chebfun/7574c77680d7e82b79626300bf255498271a72df";
const checkout =
  "https://raw.githubusercontent.com/actions/checkout/f548e57e544e1ff5a4c46bf1e1b8685f8e4a348a";
const circe =
  "https://raw.githubusercontent.com/circe/circe/b38c17d9a9dd9b761a68319cff038d75bbf0cf8d";
const cjson =
  "https://raw.githubusercontent.com/DaveGamble/cJSON/6d9f2443ab071f86e5d9b43025a40929ec41c46c";
const clap =
  "https://raw.githubusercontent.com/clap-rs/clap/db30b39a55c188763666268447050a0dacba3bf0";
const clickMan =
  "https://raw.githubusercontent.com/click-contrib/click-man/be9eac7642e32a43a93ec2c1f5deea7047bb7288";
const clPpcre =
  "https://raw.githubusercontent.com/edicl/cl-ppcre/a2ea581c23fdc184168423adbd4b4c1f48d42743";
const cobra =
  "https://raw.githubusercontent.com/spf13/cobra/adbc8813901bba65827259daa8e22ff94ec1f30e";
const codegen =
  "https://raw.githubusercontent.com/dotansimha/graphql-code-generator/11ac951a30b79369d3b0aa78f83a79d309ffcc77";
const coffeescript =
  "https://raw.githubusercontent.com/jashkenas/coffeescript/116890ee072305d3f4ad2686b70c9f28b967c11d";
const commonLispGrammar =
  "https://raw.githubusercontent.com/qingpeng9802/vscode-common-lisp/79d04dc9ca80d98e65c4f28b3d67a24a7829b18f";
const commonsLang =
  "https://raw.githubusercontent.com/apache/commons-lang/d8470d57fda340864acf5194bb56305a133fba0e";
const composable =
  "https://raw.githubusercontent.com/pointfreeco/swift-composable-architecture/bb175b544d019c7f23a2e41ae29d8c70592aeb58";
const coroutines =
  "https://raw.githubusercontent.com/Kotlin/kotlinx.coroutines/7e0d1b3e9ca83652427ae00dda7d1673f058a743";
const csstools =
  "https://raw.githubusercontent.com/csstools/postcss-plugins/1d146b524f7ef801e876f0fdcd4e5c572222b6fe";
const dartCore =
  "https://raw.githubusercontent.com/dart-lang/core/36f57a994965785d641e436b7dd3aa8a18a26f62";
const dartHttp =
  "https://raw.githubusercontent.com/dart-lang/http/8c0d66acd2385761182d34b48c4c80ca6cfa4513";
const dav1d =
  "https://raw.githubusercontent.com/videolan/dav1d/e5af12796d46cd7788e5f5349da1a27c5f7a8f1a";
const deviceVirtual =
  "https://raw.githubusercontent.com/edgexfoundry/device-virtual-go/51a4860f7a496206684d7bc404f1c64d674ea9c4";
const devise =
  "https://raw.githubusercontent.com/heartcombo/devise/05811fb8366edd08874111d0f6fb44543e1c91ef";
const directxSamples =
  "https://raw.githubusercontent.com/microsoft/DirectX-Graphics-Samples/68a2b1e97f71642924e74c7757ca21756ad221b5";
const directxSdkSamples =
  "https://raw.githubusercontent.com/walbourn/directx-sdk-samples/1ad8f0f6a3e4d9be7e54ca52640ac12b6565ab0c";
const django =
  "https://raw.githubusercontent.com/django/django/b501b8493f31cf8cba31211d59b3b78642b8cb02";
const dockerInstall =
  "https://raw.githubusercontent.com/docker/docker-install/ada7a567e59b3935bd601bb21e422da50e80e376";
const dockerPostgres =
  "https://raw.githubusercontent.com/docker-library/postgres/dfc76bb299b057785026eb2eea39556b6fe52983";
const dockerPython =
  "https://raw.githubusercontent.com/docker-library/python/f4c67ece208dead594e43628d22e3c6027dd97ab";
const dotnetDocs =
  "https://raw.githubusercontent.com/dotnet/docs/d1a7e773f847015b60202a8332d949ac9dbbb279/docs/csharp/language-reference";
const dotnetInstall =
  "https://raw.githubusercontent.com/dotnet/install-scripts/e5cf1dd2d1540ed05ac84f8eb8c5cdec2807621e";
const dotnetRuntime =
  "https://raw.githubusercontent.com/dotnet/runtime/6375d63af99b6812f11b4dd8c4a18d227e277d73";
const dplyr =
  "https://raw.githubusercontent.com/tidyverse/dplyr/819c99f7284b3a413b391c60bea49ae7bfb8bafc";
const elixirLang =
  "https://raw.githubusercontent.com/elixir-lang/elixir/cb8695250e2ff8b27c343e2a5ce91e2da7bbdfde";
const eslint =
  "https://raw.githubusercontent.com/eslint/eslint/11c66ba08381cb7cff7679d662c9f6654b6fe712";
const exposed =
  "https://raw.githubusercontent.com/JetBrains/Exposed/2bdb13cd7b4b511b07de3dde109878b6f8b06d48";
const express =
  "https://raw.githubusercontent.com/expressjs/express/bcc0551cb7a785b7772f77cb59ce55a2bc94975a";
const fastapi =
  "https://raw.githubusercontent.com/tiangolo/fastapi/5cb6272ed7e3e07eaf6978e1e65b94aca76fa8e0";
const flask =
  "https://raw.githubusercontent.com/pallets/flask/49943b5a94413a530761350f04e896f76e8d620e";
const fmt = "https://raw.githubusercontent.com/fmtlib/fmt/4ed3535092a96ac9f56fab80df83416d51bcc78e";
const foundation =
  "https://raw.githubusercontent.com/apple/swift-corelibs-foundation/cbfe1c7376ffe869d08b1b5f643d747ef0a16069";
const ggplot2 =
  "https://raw.githubusercontent.com/tidyverse/ggplot2/b638d654c8189db82a62307fefa84b1da1819da5";
const gin =
  "https://raw.githubusercontent.com/gin-gonic/gin/0f09c3a9b4626d9fe9979cf4d0521d6ae32ab646";
const githubMarkdownCss =
  "https://raw.githubusercontent.com/sindresorhus/github-markdown-css/7f38dcb9054bc5d860fac65291f5c98fef47932c";
const godotDemos =
  "https://raw.githubusercontent.com/godotengine/godot-demo-projects/b761b4cd5718a7118f2c95eb55f181d0a5f004f1";
const godotVscode =
  "https://raw.githubusercontent.com/godotengine/godot-vscode-plugin/3f2860fd76c591a6010f0d35220490933e41d01d";
const golang =
  "https://raw.githubusercontent.com/golang/go/736a1652a0d65f0eb8d95db7e8125a2d381a2cc6";
const googleapis =
  "https://raw.githubusercontent.com/googleapis/googleapis/0d0982bd9844aacc37a4e87c1cd43bbdb601884d";
const googleJavaFormat =
  "https://raw.githubusercontent.com/google/google-java-format/056a0ac101cc5c297499f1ded7062a2a65b0cdcc/core/src/test/resources/com/google/googlejavaformat/java/testdata";
const googletest =
  "https://raw.githubusercontent.com/google/googletest/a8380b01a25ebdb130097b607b3afed2a58d04ba";
const gradle =
  "https://raw.githubusercontent.com/gradle/gradle/f9f8f85075be950f7d4e2edc4d57689084481e87";
const graphiql =
  "https://raw.githubusercontent.com/graphql/graphiql/e7a5e07b6c2cb9b524831544c689e742cdc1b904";
const graphqlJs =
  "https://raw.githubusercontent.com/graphql/graphql-js/eb0bd0801ea5f9f7680e91ae575ed74397f051cb";
const grpc = "https://raw.githubusercontent.com/grpc/grpc/9a4f19513f24b48c0fbfc9c56765e553f9c6e56c";
const gson =
  "https://raw.githubusercontent.com/google/gson/57731049da3e415be3d5d34db1ca3b80f3c73810";
const guava =
  "https://raw.githubusercontent.com/google/guava/e98ea2340f6acc94ed9e2cca08976ccae68c3412";
const h5bp =
  "https://raw.githubusercontent.com/h5bp/html5-boilerplate/b6597338e695dc4a8165c5abcb2bfffa586c3ee5";
const hackSqlFake =
  "https://raw.githubusercontent.com/slackhq/hack-sql-fake/851dc8ebb5f49ec9d743e6c1a2c2a79e3d21aab4";
const haml = "https://raw.githubusercontent.com/haml/haml/4a89a4639a5bb4e6e28e1763227cabfb106e5d8b";
const helm = "https://raw.githubusercontent.com/helm/helm/bc232c5312e784e808ea95ae76f9e82d4fe142fc";
const hhvmHsl =
  "https://raw.githubusercontent.com/hhvm/hsl/16e8aa16d252ed218e357495179766adc09c3659";
const hhvmXhpLib =
  "https://raw.githubusercontent.com/hhvm/xhp-lib/4ec138f7ac9ef6d2eb646075799860459d3fb0d4";
const highlightjs =
  "https://raw.githubusercontent.com/highlightjs/highlight.js/60e092057673595fa542db0bc2b13a99df5d0551";
const homebrewInstall =
  "https://raw.githubusercontent.com/Homebrew/install/959bdd728192d78c47287c177796c3d86d111f09";
const homeManager =
  "https://raw.githubusercontent.com/nix-community/home-manager/095fef2f265c3c0da4fe315efba8f8a04495ab34";
const horse =
  "https://raw.githubusercontent.com/HashLoad/horse/a0ac019be1d29fd9deb20f61ca779d5631718bdb";
const httparser =
  "https://raw.githubusercontent.com/antlabs/httparser/622df4409cddf119cf437633f620947235d2d1eb";
const hypothesis =
  "https://raw.githubusercontent.com/hypothesis/h/18e30d6b1feda29f291140e29dbdedd33c45fb47";
const inspectLua =
  "https://raw.githubusercontent.com/kikito/inspect.lua/a8ca3120dfec48801036eaeff9335ab7a096dd24";
const javapoet =
  "https://raw.githubusercontent.com/square/javapoet/b9017a9503b76e11b4ad4c1a9f050e2d29112cb0";
const jekyll =
  "https://raw.githubusercontent.com/jekyll/jekyll/97c3bdc822df9d5bea4c269b29a28de5a5e29d70";
const jinjahtml =
  "https://raw.githubusercontent.com/samuelcolvin/jinjahtml-vscode/be729c88f723602e7b5df2e9dc5e8c016c31c38f";
const jq = "https://raw.githubusercontent.com/jqlang/jq/5c001b18d7237cce1fdba63608732163f978dd23";
const jquery =
  "https://raw.githubusercontent.com/jquery/jquery/feaa9fcdb68cdeadf013d97d8fd40848d4618578";
const jsonLua =
  "https://raw.githubusercontent.com/rxi/json.lua/dbf4b2dd2eb7c23be2773c89eb059dadd6436f94";
const julia =
  "https://raw.githubusercontent.com/JuliaLang/julia/aca9097c30df5ff53ee088a90cce5ffcea478f70";
const kafka =
  "https://raw.githubusercontent.com/apache/kafka/da5316228ee604724dbcede405ebbf7f18f1dbf3";
const kingfisher =
  "https://raw.githubusercontent.com/onevcat/Kingfisher/770465258c652c73fdef447c10004765c440e993";
const kinoBloom =
  "https://raw.githubusercontent.com/keijiro/KinoBloom/0a04c43fa47de12bb52edb325c8d3c0125d0b4ca";
const knex = "https://raw.githubusercontent.com/knex/knex/e25d54bcb707714a17f5a5744eba5c4246bb4d1d";
const kotlinxSerialization =
  "https://raw.githubusercontent.com/Kotlin/kotlinx.serialization/6f6a2e66c3dbf4a34e86a030368ecb0f7a734d22";
const ktor =
  "https://raw.githubusercontent.com/ktorio/ktor/b7809b1eb47ec68cbb9c78a52a23880caca710cd";
const kubernetes =
  "https://raw.githubusercontent.com/kubernetes/kubernetes/98687f28e4fed347d30fcd483edc8b8ee74c583c";
const ky =
  "https://raw.githubusercontent.com/sindresorhus/ky/3541888878c4d303a8bc2ad61815f4e048f55a5d";
const laravel =
  "https://raw.githubusercontent.com/laravel/framework/64dc24f5d965add4d402b4b8b64f59b561112af5";
const latexBasics =
  "https://raw.githubusercontent.com/jlelong/vscode-latex-basics/5b0f2805fca2e3e27eb089010af5b6164bd8a8fe";
const latexrun =
  "https://raw.githubusercontent.com/aclements/latexrun/38ff6ec2815654513c91f64bdf2a5760c85da26e";
const lessjs =
  "https://raw.githubusercontent.com/less/less.js/713331655e437401dfea6cd233893a69762734e1";
const leveldb =
  "https://raw.githubusercontent.com/google/leveldb/bb74ef739973a70ca9f0d90788a1da89b788c0ad";
const libjpegTurbo =
  "https://raw.githubusercontent.com/libjpeg-turbo/libjpeg-turbo/29e4d9b0178f08158fc72c6068f086c5ba27b772";
const libuv =
  "https://raw.githubusercontent.com/libuv/libuv/7228e05f3e407ed3fa59edba920b8cd825b5d83d";
const linenoise =
  "https://raw.githubusercontent.com/antirez/linenoise/a473823d74b93eab2ba83480df16ed37617493f2";
const liveDashboard =
  "https://raw.githubusercontent.com/phoenixframework/phoenix_live_dashboard/83a0bd137ed3e4c66b8037b140a2744803a48e13";
const lua = "https://raw.githubusercontent.com/lua/lua/8cb93bada561977eb370819e39d7d644e5fd0a3f";
const luaLanguageServer =
  "https://raw.githubusercontent.com/LuaLS/lua-language-server/a58fc7b01e1746c46275c71b0e61bfed40a6296d";
const luarocks =
  "https://raw.githubusercontent.com/luarocks/luarocks/85bfe36c812465b2f377877939d884a4db829a25";
const lume = "https://raw.githubusercontent.com/rxi/lume/98847e7812cf28d3d64b289b03fad71dc704547d";
const markdownlint =
  "https://raw.githubusercontent.com/DavidAnson/markdownlint/b67636d47f335cf124990faae4a72c5e9fadd613";
const masonry =
  "https://raw.githubusercontent.com/SnapKit/Masonry/8bd77ea92bbe995e14c454f821200b222e5a8804";
const mathjaxDemos =
  "https://raw.githubusercontent.com/mathjax/MathJax-demos-web/82c49422ee92dc58fbeed278532495d52c00aed0";
const matlabGrammar =
  "https://raw.githubusercontent.com/mathworks/MATLAB-Language-grammar/69dbf20c1eb19efd629c0438a2a493e60617e8de";
const mbProgressHud =
  "https://raw.githubusercontent.com/jdg/MBProgressHUD/4a7c5f3e53cdea77c5dcb8578c2ee5acacdf6781";
const mermaid =
  "https://raw.githubusercontent.com/mermaid-js/mermaid/ea53556f130b397fb6f781818ee0f1e924b429eb";
const milligram =
  "https://raw.githubusercontent.com/milligram/milligram/5e56af462aea08baf5011a045bf1bfaaef72552c";
const minikube =
  "https://raw.githubusercontent.com/kubernetes/minikube/1f8cacf5b0bdb6ecdcf1abf16da4f3d596ba7996";
const mkdocsMaterial =
  "https://raw.githubusercontent.com/squidfunk/mkdocs-material/7590e14da9fcab7c81bb2496a4c3389f0901988e";
const moby = "https://raw.githubusercontent.com/moby/moby/aed2b781abc209a639b79d00f6962b629242aa1a";
const moshi =
  "https://raw.githubusercontent.com/square/moshi/889013ec2edb8d8034902662a1dc8c4f3b3f8111";
const newtonsoft =
  "https://raw.githubusercontent.com/JamesNK/Newtonsoft.Json/52fa3aef1f2cadcd3a3f874251eddc98d3efbbaa";
const nextjs =
  "https://raw.githubusercontent.com/vercel/next.js/5a5a4cdc5263ee3ca5a14378de78d2b97dbc4378";
const nio =
  "https://raw.githubusercontent.com/apple/swift-nio/2f58d8ef84438d6517fc78bcea2f8527e3c72936";
const nixpkgs =
  "https://raw.githubusercontent.com/NixOS/nixpkgs/084f878659a86f432881f0267c50863df444e925";
const nlohmannJson =
  "https://raw.githubusercontent.com/nlohmann/json/e32051125faf95dc64d49a129959b6742b9ffee9";
const nodejs =
  "https://raw.githubusercontent.com/nodejs/node/3556d018a4863a42fba62a927e7e605c1e8cf128";
const normalize =
  "https://raw.githubusercontent.com/necolas/normalize.css/fc091cce1534909334c1911709a39c22d406977b";
const nvm = "https://raw.githubusercontent.com/nvm-sh/nvm/5e38bc0caed342356ffd26eb21e0e9b995ac228b";
const nvmMake =
  "https://raw.githubusercontent.com/nvm-sh/nvm/16df5aa69aeda3814703e14f9d35a4f60220dd37";
const ohmyzsh =
  "https://raw.githubusercontent.com/ohmyzsh/ohmyzsh/b509b1c6ed0c1ba37de12cbd37f30b2b2f61193a";
const okhttp =
  "https://raw.githubusercontent.com/square/okhttp/16fb6aef3aee1c4645fc8d24af01f8a4dc128ebf";
const penlight =
  "https://raw.githubusercontent.com/lunarmodules/Penlight/7f3351f226c2f643aaa1d3afa8d7293dd8a1d985";
const petstore =
  "https://raw.githubusercontent.com/swagger-api/swagger-petstore/5cb909fc7780bc708151bce0014939acba8b212a";
const pgvector =
  "https://raw.githubusercontent.com/pgvector/pgvector/1d5ef0a160cadec08f754528669ce17e20eab38c";
const poetry =
  "https://raw.githubusercontent.com/python-poetry/poetry/6ecadf5b71309b1da4f00949cc349a79884cff8f";
const postgres =
  "https://raw.githubusercontent.com/postgres/postgres/5681f0cfa5acfdc5146e2b74ff5b7e940df039f3";
const powershell =
  "https://raw.githubusercontent.com/PowerShell/PowerShell/2725d6aaa6e67219b6c9902adf7b74c52e0371a3";
const preact =
  "https://raw.githubusercontent.com/preactjs/preact/81dbe69d39e948b2305193d2622c225699311083";
const prettier =
  "https://raw.githubusercontent.com/prettier/prettier/a02e92be26ec8963a07aa9500a6c20e24599e95b";
const prometheus =
  "https://raw.githubusercontent.com/prometheus/prometheus/b0c3a30ab2a09b88e64d876017a0134aa2f38f40";
const prometheusGo =
  "https://raw.githubusercontent.com/prometheus/prometheus/b0c3a30ab2a09b88e64d876017a0134aa2f38f40";
const puma = "https://raw.githubusercontent.com/puma/puma/c0df0c19dde943c3f5c25cd67caa984dfa84e3da";
const pyenv =
  "https://raw.githubusercontent.com/pyenv/pyenv/e6669f0a84df60daba8672c3b3f0caebd0fdcef8";
const pytest =
  "https://raw.githubusercontent.com/pytest-dev/pytest/1211245aa72f1efe07bcfce63a7c543156cee976";
const quicklispClient =
  "https://raw.githubusercontent.com/quicklisp/quicklisp-client/6d96fd86c114345bd74d995bb296fae46f1f26ec";
const r8brain =
  "https://raw.githubusercontent.com/avaneev/r8brain-free-src/cb2abb9977efe2471979b380ed95daa56ab4fdb9";
const rack = "https://raw.githubusercontent.com/rack/rack/da90464e3fa93e3cb49dc2d4ede798e6c6b70b4f";
const rag =
  "https://raw.githubusercontent.com/jxnl/n-levels-of-rag/2ce1106b0163d11fcf7959187b42f0d3a67fbe05";
const rails =
  "https://raw.githubusercontent.com/rails/rails/f21e7f42b510327f6bc57dcb7fcc9825d4670a91";
const rake = "https://raw.githubusercontent.com/ruby/rake/3f29d39daa688eb51cd975c06b1501320f10b911";
const rapidjson =
  "https://raw.githubusercontent.com/Tencent/rapidjson/24b5e7a8b27f42fa16b96fc70aade9106cf7102f";
const reactNative =
  "https://raw.githubusercontent.com/facebook/react-native/25d63d471a91cf9c2141bbe8dab6802eb73c2567";
const requests =
  "https://raw.githubusercontent.com/psf/requests/3c7baaa05ab4aa49cc819ce3a819d260de19c157";
const rewrite =
  "https://raw.githubusercontent.com/openrewrite/rewrite/03d32965a3cdbf06f2717eb3ca706a162039703c";
const rich =
  "https://raw.githubusercontent.com/Textualize/rich/9d8f9a372cc5916fd4781fec207ced7ddac2f08f";
const ripgrep =
  "https://raw.githubusercontent.com/BurntSushi/ripgrep/91f5d22ef48bde459d90a8c7dbeab416e97d0f2b";
const rome =
  "https://raw.githubusercontent.com/rometools/rome/6b4a7e89cbf67dab0be32e7517f3d8ae3c2b4d75";
const roslyn =
  "https://raw.githubusercontent.com/dotnet/roslyn/868edfafce0460b50e1abe82f1bb0872979dbf0a";
const rspecCore =
  "https://raw.githubusercontent.com/rspec/rspec-core/aec5f49485d97908183dbe790a7fefb8baaa8091";
const rubocop =
  "https://raw.githubusercontent.com/rubocop/rubocop/09c38e2526622e5c08a73ebff58fd2f4bed35ffe";
const rubyBuild =
  "https://raw.githubusercontent.com/rbenv/ruby-build/4ef3159f94dd66c8325efb42db2faeb7d5732db0";
const ruff =
  "https://raw.githubusercontent.com/astral-sh/ruff/f10755306e3e932fd127960acb2c892fafb87410";
const rustc =
  "https://raw.githubusercontent.com/rust-lang/rust/ae36fe22c7e590df40ffd53ac25fea35597c3f3d";
/** Shiki's sample of each bundled language, as `<id>.sample`. */
export const samples =
  "https://raw.githubusercontent.com/shikijs/textmate-grammars-themes/8f1828ebccc57930cf0adde9b35ae929584fe191/samples";
const scala3 =
  "https://raw.githubusercontent.com/scala/scala3/d71919d08172571e6a5c9392f186b2a6a4413097";
const sdwebimage =
  "https://raw.githubusercontent.com/SDWebImage/SDWebImage/c3ad5e1a9bf55c9b76d4c362430b5fcded96c502";
const serde =
  "https://raw.githubusercontent.com/serde-rs/serde/0db9b3b504bcb0a7fa9cf001429869519afd3e9a";
const shadcn =
  "https://raw.githubusercontent.com/shadcn-ui/ui/4aaea19d9cff3e0908e12a8c1d504b8c5ec34610";
const snapshotTesting =
  "https://raw.githubusercontent.com/pointfreeco/swift-snapshot-testing/0c6380dd46cd45e00f2bf87cf6002f3478e84452";
const spdlog =
  "https://raw.githubusercontent.com/gabime/spdlog/6d9805df3f588402b17073dcd13eb569ceda864d";
const splitSequence =
  "https://raw.githubusercontent.com/sharplispers/split-sequence/89a10b4d697f03eb32ade3c373c4fd69800a841a";
const sqitch =
  "https://raw.githubusercontent.com/sqitchers/sqitch/b08e5c8a773ee4ab5ea4ab7cf6f7a16c55d6994e";
const sqlalchemy =
  "https://raw.githubusercontent.com/sqlalchemy/sqlalchemy/679372836fe7343683248467d276036a6d6f1673";
const sqlServerSamples =
  "https://raw.githubusercontent.com/microsoft/sql-server-samples/3c71696a3942879f0481f3bd65fe112a40023f18";
const starlight =
  "https://raw.githubusercontent.com/withastro/starlight/0a7c69ce22a4ca7b5082f9bfa5f8a61df7409859";
const stringProcessing =
  "https://raw.githubusercontent.com/swiftlang/swift-experimental-string-processing/93065a071c4bcfc5b23e9ee3dec49f9bc9b257ee";
const svelte =
  "https://raw.githubusercontent.com/sveltejs/svelte/628098d2c662fabf4c1f3cf6564c6b20964ad9a8";
const svelteKit =
  "https://raw.githubusercontent.com/sveltejs/kit/decaf66ff3198b70a4fafa0242f60c6a07481ee3";
const svelteSiteKit =
  "https://raw.githubusercontent.com/sveltejs/svelte.dev/d3b7b75aadce5184bf52ca211f58ec5ba0130bd8/packages/site-kit";
const swiftAlgorithms =
  "https://raw.githubusercontent.com/apple/swift-algorithms/5b7143f8e291dee0e14c118fd0212487f0b37af5";
const swiftTesting =
  "https://raw.githubusercontent.com/swiftlang/swift-testing/87ec972e0b5725ee02b31a6e9ed690d85abb460a";
const swiftTests =
  "https://raw.githubusercontent.com/swiftlang/swift/f21f2c19ef734859c366829e0d23927813040968";
const tailwind =
  "https://raw.githubusercontent.com/tailwindlabs/tailwindcss/2626ae6ceddf36069ab6d55c53a5857c1e2e360a";
const terraformAwsVpc =
  "https://raw.githubusercontent.com/terraform-aws-modules/terraform-aws-vpc/b3abd6df2ecf052451a361ed55b8f06f8742a795";
const terragrunt =
  "https://raw.githubusercontent.com/gruntwork-io/terragrunt/bce50e6e9bd6340b0cec4fe7d03c7cf11218d63b";
const testify =
  "https://raw.githubusercontent.com/stretchr/testify/87a7b9d57689f6579db2da795ab8deeab29cb724";
const thor =
  "https://raw.githubusercontent.com/rails/thor/cb11e8e87b3cfe6bc9f6d4b092897f0dfda2476d";
const threeJs =
  "https://raw.githubusercontent.com/mrdoob/three.js/f06340e459f19609d3dd82253f38831f58ab6c84";
const todomvc =
  "https://raw.githubusercontent.com/tastejs/todomvc/ff43b02e59dfa604386bb382034b2cd07c2bcd8a";
const tokio =
  "https://raw.githubusercontent.com/tokio-rs/tokio/b499257ef62bd631b83a988d371f4330f545670c";
const tomcat =
  "https://raw.githubusercontent.com/apache/tomcat/1b2785c63ca0e0f9a242745b16f26924b5488ddd";
const tomlTest =
  "https://raw.githubusercontent.com/toml-lang/toml-test/96fd088448ec0f4d9f061c730ed7854399c46faf";
const traefik =
  "https://raw.githubusercontent.com/traefik/traefik/38d53dd06c53c7e9bd08e57b217e72686d823610";
const turbine =
  "https://raw.githubusercontent.com/cashapp/turbine/8c4e8c9b391d75ac9d7a168cca34b1bf99ed2cb0";
const typeorm =
  "https://raw.githubusercontent.com/typeorm/typeorm/5bdc67882dee5a02d975d5ed140c9c3f91661116";
const typescriptTests =
  "https://raw.githubusercontent.com/microsoft/TypeScript/c63de15a992d37f0d6cec03ac7631872838602cb/tests/cases";
const unity =
  "https://raw.githubusercontent.com/ThrowTheSwitch/Unity/54f864cf6027a50f4cc5424616e9e01e1bb729da";
const unityBuiltinShaders =
  "https://raw.githubusercontent.com/TwoTailsGames/Unity-Built-in-Shaders/6a63f93bc1f20ce6cd47f981c7494e8328915621";
const viewsWidgets =
  "https://raw.githubusercontent.com/android/views-widgets-samples/2238cc873501f9cda63605051de11832bb736a8a";
const viper =
  "https://raw.githubusercontent.com/spf13/viper/528f7416c4b56a4948673984b190bf8713f0c3c4";
const vite =
  "https://raw.githubusercontent.com/vitejs/vite/b3cb0575aff63004a71301a1ec798aeea2aa05d7";
const vitepress =
  "https://raw.githubusercontent.com/vuejs/vitepress/00c9d790543790e054b145db4e00e009f25c15f3";
const vitest =
  "https://raw.githubusercontent.com/vitest-dev/vitest/7a3844954d8753fc0d5bed76a96ffd3a21716c22";
const vscode =
  "https://raw.githubusercontent.com/microsoft/vscode/a4e689ae13ef7a1fe9b515656b51c9be7c274294";
/** The fidelity stand-ins of three languages, in `standIns` below. */
const vscodeColorizeFixtures =
  "https://raw.githubusercontent.com/microsoft/vscode/d5b3834b4da716541a3a5cb8483cf3675cbdd29f/extensions/vscode-colorize-tests/test/colorize-fixtures";
const vue = "https://raw.githubusercontent.com/vuejs/core/68f25a4a1957710de71731702bd42e05535f494b";
const woo =
  "https://raw.githubusercontent.com/fukamachi/woo/51b8cb2653116cd05f6a8d0029719ce6ce106711";
const wpt =
  "https://raw.githubusercontent.com/web-platform-tests/wpt/de15fbf9d7e83a7d0bc66e2b9231a7b059496ca0";
const xerces =
  "https://raw.githubusercontent.com/apache/xerces2-j/cf0c517a41b31b0242b96ab1af9627a3ab07fcd2";
const xv6 =
  "https://raw.githubusercontent.com/mit-pdos/xv6-public/eeb7b415dbcb12cc362d0783e41c3d1f44066b17";
const yamlTestSuite =
  "https://raw.githubusercontent.com/yaml/yaml-test-suite/6ad3d2c62885d82fc349026c136ef560838fdf3d";
const yykit =
  "https://raw.githubusercontent.com/ibireme/YYKit/4e1bd1cfcdb3331244b219cbd37cc9b1ccb62b7a";
const zap =
  "https://raw.githubusercontent.com/uber-go/zap/4892335e05f14bce8a98a69a577fcf3844a42623";
const zig =
  "https://raw.githubusercontent.com/ziglang/zig/738d2be9d6b6ef3ff3559130c05159ef53336224";
const zlib =
  "https://raw.githubusercontent.com/madler/zlib/aaa772ce5c6d0023204c6ee45c59cf70c8372c51";
const zls =
  "https://raw.githubusercontent.com/zigtools/zls/b3e65123f1bf455cea491ba7069bebd5f93e6839";
const zod =
  "https://raw.githubusercontent.com/colinhacks/zod/2554b70c3d4a80273381e61d527d820720626440";

export const inputs: Input[] = [
  // Assembly runs on the TextMate engine.
  {
    lang: "asm",
    name: "blake3-sse41-msvc",
    url: `${blake3}/c/blake3_sse41_x86-64_windows_msvc.asm`,
  },
  { lang: "asm", name: "coverage", text: asmCoverage },
  { lang: "asm", name: "dav1d-cpuid", url: `${dav1d}/src/x86/cpuid.asm` },
  { lang: "asm", name: "dav1d-msac", url: `${dav1d}/src/x86/msac.asm` },
  {
    lang: "asm",
    name: "libjpeg-turbo-jquanti-avx2",
    url: `${libjpegTurbo}/simd/x86_64/jquanti-avx2.asm`,
  },
  { lang: "asm", name: "libjpeg-turbo-jsimdcpu", url: `${libjpegTurbo}/simd/x86_64/jsimdcpu.asm` },
  { lang: "asm", name: "sample", url: `${samples}/asm.sample` },
  { lang: "asm", name: "xv6-bootasm", url: `${xv6}/bootasm.S` },
  { lang: "asm", name: "xv6-entry", url: `${xv6}/entry.S` },
  { lang: "asm", name: "xv6-swtch", url: `${xv6}/swtch.S` },
  { lang: "asm", name: "xv6-trapasm", url: `${xv6}/trapasm.S` },
  {
    lang: "astro",
    name: "basics-welcome",
    url: `${astro}/examples/basics/src/components/Welcome.astro`,
  },
  { lang: "astro", name: "blog-header", url: `${astro}/examples/blog/src/components/Header.astro` },
  { lang: "astro", name: "coverage", text: astroCoverage },
  {
    lang: "astro",
    name: "hackernews-toggle",
    url: `${astro}/examples/hackernews/src/components/Toggle.astro`,
  },
  {
    lang: "astro",
    name: "markdoc-aside",
    url: `${astro}/examples/with-markdoc/src/components/Aside.astro`,
  },
  {
    lang: "astro",
    name: "portfolio-base-layout",
    url: `${astro}/examples/portfolio/src/layouts/BaseLayout.astro`,
  },
  {
    lang: "astro",
    name: "portfolio-index",
    url: `${astro}/examples/portfolio/src/pages/index.astro`,
  },
  {
    lang: "astro",
    name: "portfolio-nav",
    url: `${astro}/examples/portfolio/src/components/Nav.astro`,
  },
  {
    lang: "astro",
    name: "portfolio-theme-toggle",
    url: `${astro}/examples/portfolio/src/components/ThemeToggle.astro`,
  },
  { lang: "astro", name: "sample", url: `${samples}/astro.sample` },
  {
    lang: "astro",
    name: "starlight-tabs",
    url: `${starlight}/packages/starlight/src/user-components/Tabs.astro`,
  },
  { lang: "bat", name: "coverage", text: batCoverage },
  { lang: "bat", name: "gradlew", url: `${gradle}/gradlew.bat` },
  { lang: "bat", name: "sample", url: `${samples}/bat.sample` },
  { lang: "bat", name: "tomcat-catalina", url: `${tomcat}/bin/catalina.bat` },
  { lang: "bat", name: "tomcat-setclasspath", url: `${tomcat}/bin/setclasspath.bat` },
  // Shiki's Markdown grammar has no Blade fence, so no Markdown input embeds
  // Blade.
  { lang: "blade", name: "coverage", text: bladeCoverage },
  { lang: "blade", name: "coverage-php", text: bladeCoveragePhp },
  {
    lang: "blade",
    name: "laravel-exception-query",
    url: `${laravel}/src/Illuminate/Foundation/resources/exceptions/renderer/components/query.blade.php`,
  },
  {
    lang: "blade",
    name: "laravel-exception-show",
    url: `${laravel}/src/Illuminate/Foundation/resources/exceptions/renderer/show.blade.php`,
  },
  {
    lang: "blade",
    name: "laravel-exceptions-minimal",
    url: `${laravel}/src/Illuminate/Foundation/Exceptions/views/minimal.blade.php`,
  },
  {
    lang: "blade",
    name: "laravel-mail-layout",
    url: `${laravel}/src/Illuminate/Mail/resources/views/html/layout.blade.php`,
  },
  {
    lang: "blade",
    name: "laravel-notification-email",
    url: `${laravel}/src/Illuminate/Notifications/resources/views/email.blade.php`,
  },
  {
    lang: "blade",
    name: "laravel-pagination-bootstrap-5",
    url: `${laravel}/src/Illuminate/Pagination/resources/views/bootstrap-5.blade.php`,
  },
  {
    lang: "blade",
    name: "laravel-pagination-tailwind",
    url: `${laravel}/src/Illuminate/Pagination/resources/views/tailwind.blade.php`,
  },
  { lang: "blade", name: "sample", url: `${samples}/blade.sample` },
  { lang: "c", name: "cjson", url: `${cjson}/cJSON.c` },
  { lang: "c", name: "coverage", text: cCoverage },
  { lang: "c", name: "jq-print", url: `${jq}/src/jv_print.c` },
  { lang: "c", name: "libuv-core", url: `${libuv}/src/unix/core.c` },
  { lang: "c", name: "libuv-freertos-startup", url: `${libuv}/test/freertos/mps2/startup.c` },
  { lang: "c", name: "linenoise", url: `${linenoise}/linenoise.c` },
  { lang: "c", name: "lua-vm", url: `${lua}/lvm.c` },
  { lang: "c", name: "sample", url: `${samples}/c.sample` },
  { lang: "c", name: "zlib-inflate", url: `${zlib}/inflate.c` },
  // Shiki's Markdown grammar has no CMake fence, so no Markdown input embeds
  // CMake.
  { lang: "cmake", name: "catch2-lists", url: `${catch2}/CMakeLists.txt` },
  { lang: "cmake", name: "coverage", text: cmakeCoverage },
  {
    lang: "cmake",
    name: "googletest-utils",
    url: `${googletest}/googletest/cmake/internal_utils.cmake`,
  },
  { lang: "cmake", name: "json-lists", url: `${nlohmannJson}/CMakeLists.txt` },
  { lang: "cmake", name: "sample", url: `${samples}/cmake.sample` },
  // CoffeeScript runs on the TextMate engine, which hands its embedded
  // JavaScript to the JavaScript lexer.
  { lang: "coffee", name: "coffeescript-browser", url: `${coffeescript}/src/browser.coffee` },
  { lang: "coffee", name: "coffeescript-cake", url: `${coffeescript}/src/cake.coffee` },
  { lang: "coffee", name: "coffeescript-helpers", url: `${coffeescript}/src/helpers.coffee` },
  // Backticks hold JavaScript, in a capture on one line and in a block over several.
  {
    lang: "coffee",
    name: "coffeescript-javascript-literals",
    url: `${coffeescript}/test/javascript_literals.coffee`,
  },
  { lang: "coffee", name: "coffeescript-optparse", url: `${coffeescript}/src/optparse.coffee` },
  { lang: "coffee", name: "coffeescript-repl", url: `${coffeescript}/src/repl.coffee` },
  { lang: "coffee", name: "coverage", text: coffeeCoverage },
  { lang: "coffee", name: "sample", url: `${samples}/coffee.sample` },
  { lang: "common-lisp", name: "cl-ppcre-optimize", url: `${clPpcre}/optimize.lisp` },
  { lang: "common-lisp", name: "cl-ppcre-regex-class", url: `${clPpcre}/regex-class.lisp` },
  { lang: "common-lisp", name: "cl-ppcre-scanner", url: `${clPpcre}/scanner.lisp` },
  { lang: "common-lisp", name: "coverage", text: commonLispCoverage },
  {
    lang: "common-lisp",
    name: "grammar-demo",
    url: `${commonLispGrammar}/syntaxes/fixtures/cases/demo.lsp`,
  },
  {
    lang: "common-lisp",
    name: "grammar-format-strings",
    url: `${commonLispGrammar}/syntaxes/fixtures/cases/fstr.lsp`,
  },
  { lang: "common-lisp", name: "quicklisp-dist", url: `${quicklispClient}/quicklisp/dist.lisp` },
  { lang: "common-lisp", name: "quicklisp-http", url: `${quicklispClient}/quicklisp/http.lisp` },
  { lang: "common-lisp", name: "sample", url: `${samples}/common-lisp.sample` },
  { lang: "common-lisp", name: "split-sequence-list", url: `${splitSequence}/list.lisp` },
  { lang: "common-lisp", name: "split-sequence-vector", url: `${splitSequence}/vector.lisp` },
  { lang: "common-lisp", name: "woo-main", url: `${woo}/src/woo.lisp` },
  { lang: "common-lisp", name: "woo-response", url: `${woo}/src/response.lisp` },
  {
    lang: "cpp",
    name: "absl-any-invocable",
    url: `${abseil}/absl/functional/internal/any_invocable.h`,
  },
  {
    lang: "cpp",
    name: "absl-any-invocable-test",
    url: `${abseil}/absl/functional/any_invocable_test.h`,
  },
  { lang: "cpp", name: "absl-check-op", url: `${abseil}/absl/log/internal/check_op.h` },
  { lang: "cpp", name: "absl-cpu-detect", url: `${abseil}/absl/base/internal/cpu_detect.cc` },
  {
    lang: "cpp",
    name: "absl-crc-x86-arm-combined",
    url: `${abseil}/absl/crc/internal/crc_x86_arm_combined.cc`,
  },
  { lang: "cpp", name: "absl-crc32c", url: `${abseil}/absl/crc/crc32c.h` },
  {
    lang: "cpp",
    name: "absl-dynamic-annotations",
    url: `${abseil}/absl/base/internal/dynamic_annotations.h`,
  },
  {
    lang: "cpp",
    name: "absl-exception-safety-testing",
    url: `${abseil}/absl/base/internal/exception_safety_testing.h`,
  },
  { lang: "cpp", name: "absl-flag", url: `${abseil}/absl/flags/flag.h` },
  { lang: "cpp", name: "absl-flag-internal", url: `${abseil}/absl/flags/internal/flag.h` },
  { lang: "cpp", name: "absl-flag-test", url: `${abseil}/absl/flags/flag_test.cc` },
  { lang: "cpp", name: "absl-hash-benchmark", url: `${abseil}/absl/hash/hash_benchmark.cc` },
  { lang: "cpp", name: "absl-mutex", url: `${abseil}/absl/synchronization/mutex.h` },
  {
    lang: "cpp",
    name: "absl-profile-builder",
    url: `${abseil}/absl/profiling/internal/profile_builder.cc`,
  },
  {
    lang: "cpp",
    name: "absl-status-matchers",
    url: `${abseil}/absl/status/internal/status_matchers.h`,
  },
  { lang: "cpp", name: "absl-str-split", url: `${abseil}/absl/strings/str_split.h` },
  { lang: "cpp", name: "absl-symbolize-test", url: `${abseil}/absl/debugging/symbolize_test.cc` },
  { lang: "cpp", name: "benchmark-core", url: `${benchmark}/src/benchmark.cc` },
  { lang: "cpp", name: "benchmark-sysinfo", url: `${benchmark}/src/sysinfo.cc` },
  { lang: "cpp", name: "coverage", text: cppCoverage },
  { lang: "cpp", name: "fmt-c", url: `${fmt}/include/fmt/fmt-c.h` },
  { lang: "cpp", name: "fmt-core-test", url: `${fmt}/test/core-test.cc` },
  { lang: "cpp", name: "fmt-gtest-extra", url: `${fmt}/test/gtest-extra.h` },
  { lang: "cpp", name: "fmt-ranges", url: `${fmt}/include/fmt/ranges.h` },
  { lang: "cpp", name: "fmt-xchar-test", url: `${fmt}/test/xchar-test.cc` },
  { lang: "cpp", name: "leveldb-version-set", url: `${leveldb}/db/version_set.cc` },
  { lang: "cpp", name: "rapidjson-reader", url: `${rapidjson}/include/rapidjson/reader.h` },
  { lang: "cpp", name: "sample", url: `${samples}/cpp.sample` },
  { lang: "cpp", name: "spdlog-logger", url: `${spdlog}/include/spdlog/logger.h` },
  { lang: "csharp", name: "coverage", text: csharpCoverage },
  {
    lang: "csharp",
    name: "docs-async-wpf",
    url: `${dotnetDocs}/keywords/snippets/async/wpf/MainWindow.xaml.cs`,
  },
  {
    lang: "csharp",
    name: "docs-bitwise-shift",
    url: `${dotnetDocs}/operators/snippets/shared/BitwiseAndShiftOperators.cs`,
  },
  {
    lang: "csharp",
    name: "docs-closed-hierarchy-patterns",
    url: `${dotnetDocs}/operators/snippets/patterns/ClosedHierarchyPatterns.cs`,
  },
  {
    lang: "csharp",
    name: "docs-delegate-operator",
    url: `${dotnetDocs}/operators/snippets/shared/DelegateOperator.cs`,
  },
  {
    lang: "csharp",
    name: "docs-doc-comments",
    url: `${dotnetDocs}/xmldoc/snippets/xmldoc/DocComments.cs`,
  },
  { lang: "csharp", name: "docs-events", url: `${dotnetDocs}/keywords/snippets/events.cs` },
  {
    lang: "csharp",
    name: "docs-exception-example",
    url: `${dotnetDocs}/statements/snippets/exception-handling-statements/ExampleClass.cs`,
  },
  {
    lang: "csharp",
    name: "docs-fixed",
    url: `${dotnetDocs}/snippets/unsafe-code/FixedKeywordExamples.cs`,
  },
  {
    lang: "csharp",
    name: "docs-generic-where",
    url: `${dotnetDocs}/keywords/snippets/GenericWhereConstraints.cs`,
  },
  {
    lang: "csharp",
    name: "docs-goto",
    url: `${dotnetDocs}/statements/snippets/jump-statements/GotoStatement.cs`,
  },
  { lang: "csharp", name: "docs-group", url: `${dotnetDocs}/keywords/snippets/group.cs` },
  {
    lang: "csharp",
    name: "docs-keywords-contextual",
    url: `${dotnetDocs}/keywords/snippets/csrefKeywordsContextual.cs`,
  },
  {
    lang: "csharp",
    name: "docs-keywords-modifiers",
    url: `${dotnetDocs}/keywords/snippets/csrefKeywordsModifiers.cs`,
  },
  { lang: "csharp", name: "docs-lock", url: `${dotnetDocs}/statements/snippets/lock/Program.cs` },
  {
    lang: "csharp",
    name: "docs-raw-string-literal",
    url: `${dotnetDocs}/tokens/snippets/raw-string-literal.cs`,
  },
  {
    lang: "csharp",
    name: "docs-record-type",
    url: `${dotnetDocs}/builtin-types/snippets/shared/RecordType.cs`,
  },
  {
    lang: "csharp",
    name: "docs-string-interpolation",
    url: `${dotnetDocs}/tokens/snippets/string-interpolation.cs`,
  },
  {
    lang: "csharp",
    name: "docs-union-body-members",
    url: `${dotnetDocs}/builtin-types/snippets/unions/BodyMembers.cs`,
  },
  {
    lang: "csharp",
    name: "docs-using-alias",
    url: `${dotnetDocs}/keywords/snippets/UsingAliasQualifier.cs`,
  },
  {
    lang: "csharp",
    name: "docs-value-tuples",
    url: `${dotnetDocs}/builtin-types/snippets/shared/ValueTuples.cs`,
  },
  {
    lang: "csharp",
    name: "docs-var-pattern",
    url: `${dotnetDocs}/operators/snippets/patterns/VarPattern.cs`,
  },
  {
    lang: "csharp",
    name: "newtonsoft-json-convert",
    url: `${newtonsoft}/Src/Newtonsoft.Json/JsonConvert.cs`,
  },
  {
    lang: "csharp",
    name: "roslyn-text-span",
    url: `${roslyn}/src/Compilers/Core/Portable/Text/TextSpan.cs`,
  },
  {
    lang: "csharp",
    name: "runtime-linq-where",
    url: `${dotnetRuntime}/src/libraries/System.Linq/src/System/Linq/Where.cs`,
  },
  {
    lang: "csharp",
    name: "runtime-stack",
    url: `${dotnetRuntime}/src/libraries/System.Collections/src/System/Collections/Generic/Stack.cs`,
  },
  { lang: "csharp", name: "sample", url: `${samples}/csharp.sample` },
  { lang: "css", name: "charset-no-space", text: cssCharsetNoSpace },
  { lang: "css", name: "charset-unclosed", text: cssCharsetUnclosed },
  { lang: "css", name: "charset-unquoted", text: cssCharsetUnquoted },
  { lang: "css", name: "coverage", text: cssCoverage },
  { lang: "css", name: "github-markdown", url: `${githubMarkdownCss}/github-markdown.css` },
  {
    lang: "css",
    name: "highlightjs-atom-one-dark",
    url: `${highlightjs}/src/styles/atom-one-dark.css`,
  },
  { lang: "css", name: "highlightjs-github", url: `${highlightjs}/src/styles/github.css` },
  {
    lang: "css",
    name: "lessjs-at-rules-compressed-evaluation",
    url: `${lessjs}/packages/test-data/tests-config/at-rules-compressed-evaluation/at-rules-compressed-evaluation.css`,
  },
  {
    lang: "css",
    name: "lessjs-css-3",
    url: `${lessjs}/packages/test-data/tests-unit/css-3/css-3.css`,
  },
  {
    lang: "css",
    name: "lessjs-math-strict",
    url: `${lessjs}/packages/test-data/tests-config/math/strict/css.css`,
  },
  {
    lang: "css",
    name: "lessjs-media",
    url: `${lessjs}/packages/test-data/tests-unit/media/media.css`,
  },
  {
    lang: "css",
    name: "lessjs-selectors",
    url: `${lessjs}/packages/test-data/tests-unit/selectors/selectors.css`,
  },
  { lang: "css", name: "milligram", url: `${milligram}/dist/milligram.css` },
  { lang: "css", name: "normalize", url: `${normalize}/normalize.css` },
  { lang: "css", name: "sample", url: `${samples}/css.sample` },
  {
    lang: "css",
    name: "tailwind-preflight",
    url: `${tailwind}/packages/tailwindcss/preflight.css`,
  },
  { lang: "csv", name: "coverage", text: csvCoverage },
  { lang: "cue", name: "coverage", text: cueCoverage },
  {
    lang: "dart",
    name: "collection-algorithms",
    url: `${dartCore}/pkgs/collection/lib/src/algorithms.dart`,
  },
  { lang: "dart", name: "coverage", text: dartCoverage },
  {
    lang: "dart",
    name: "http-base-request",
    url: `${dartHttp}/pkgs/http/lib/src/base_request.dart`,
  },
  { lang: "dart", name: "http-client", url: `${dartHttp}/pkgs/http/lib/src/client.dart` },
  { lang: "dart", name: "sample", url: `${samples}/dart.sample` },
  { lang: "diff", name: "coverage", text: diffCoverage },
  {
    lang: "diff",
    name: "cranelift-stdarch-sve",
    url: `${rustc}/compiler/rustc_codegen_cranelift/patches/0001-stdarch-Disable-SVE.patch`,
  },
  {
    lang: "diff",
    name: "cranelift-stdlib-atomics",
    url: `${rustc}/compiler/rustc_codegen_cranelift/patches/0027-stdlib-128bit-atomic-operations.patch`,
  },
  {
    lang: "diff",
    name: "cranelift-sysroot-tests",
    url: `${rustc}/compiler/rustc_codegen_cranelift/patches/0028-sysroot_tests-Disable-long-running-tests.patch`,
  },
  {
    lang: "diff",
    name: "mir-opt-gvn-cast",
    url: `${rustc}/tests/mir-opt/const_prop/cast.main.GVN.diff`,
  },
  {
    lang: "diff",
    name: "mir-opt-gvn-slices",
    url: `${rustc}/tests/mir-opt/gvn.slices.GVN.panic-abort.diff`,
  },
  { lang: "diff", name: "sample", url: `${samples}/diff.sample` },
  {
    lang: "diff",
    name: "vscode-foundry-local-sdk",
    url: `${vscode}/build/npm/patches/foundry-local-sdk.patch`,
  },
  { lang: "docker", name: "buildx", url: `${buildx}/Dockerfile` },
  { lang: "docker", name: "coverage", text: dockerCoverage },
  { lang: "docker", name: "moby", url: `${moby}/Dockerfile` },
  { lang: "docker", name: "next-with-docker", url: `${nextjs}/examples/with-docker/Dockerfile` },
  { lang: "docker", name: "postgres-bookworm", url: `${dockerPostgres}/18/bookworm/Dockerfile` },
  { lang: "docker", name: "prometheus", url: `${prometheus}/Dockerfile` },
  {
    lang: "docker",
    name: "python-slim-bookworm",
    url: `${dockerPython}/3.13/slim-bookworm/Dockerfile`,
  },
  { lang: "docker", name: "sample", url: `${samples}/docker.sample` },
  { lang: "dotenv", name: "coverage", text: dotenvCoverage },
  // Elixir runs on the TextMate engine. Its `~H` and `~L` sigils hand HTML
  // to its lexer.
  { lang: "elixir", name: "coverage", text: elixirCoverage },
  { lang: "elixir", name: "elixir-keyword", url: `${elixirLang}/lib/elixir/lib/keyword.ex` },
  { lang: "elixir", name: "elixir-map-set", url: `${elixirLang}/lib/elixir/lib/map_set.ex` },
  { lang: "elixir", name: "elixir-range", url: `${elixirLang}/lib/elixir/lib/range.ex` },
  { lang: "elixir", name: "embedded", text: elixirEmbedded },
  {
    lang: "elixir",
    name: "live-dashboard-layered-graph",
    url: `${liveDashboard}/lib/phoenix/live_dashboard/components/layered_graph_component.ex`,
  },
  {
    lang: "elixir",
    name: "live-dashboard-nav-bar",
    url: `${liveDashboard}/lib/phoenix/live_dashboard/components/nav_bar_component.ex`,
  },
  {
    lang: "elixir",
    name: "live-dashboard-table",
    url: `${liveDashboard}/lib/phoenix/live_dashboard/components/table_component.ex`,
  },
  { lang: "elixir", name: "sample", url: `${samples}/elixir.sample` },
  { lang: "erb", name: "coverage", text: erbCoverage },
  {
    lang: "erb",
    name: "devise-confirmation-instructions",
    url: `${devise}/app/views/devise/mailer/confirmation_instructions.html.erb`,
  },
  {
    lang: "erb",
    name: "devise-error-messages",
    url: `${devise}/app/views/devise/shared/_error_messages.html.erb`,
  },
  {
    lang: "erb",
    name: "devise-registrations-edit",
    url: `${devise}/app/views/devise/registrations/edit.html.erb`,
  },
  {
    lang: "erb",
    name: "devise-sessions-new",
    url: `${devise}/app/views/devise/sessions/new.html.erb`,
  },
  {
    lang: "erb",
    name: "devise-shared-links",
    url: `${devise}/app/views/devise/shared/_links.html.erb`,
  },
  {
    lang: "erb",
    name: "rails-app-layout",
    url: `${rails}/railties/lib/rails/generators/rails/app/templates/app/views/layouts/application.html.erb.tt`,
  },
  {
    lang: "erb",
    name: "rails-info-notes",
    url: `${rails}/railties/lib/rails/templates/rails/info/notes.html.erb`,
  },
  {
    lang: "erb",
    name: "rails-mailer-email",
    url: `${rails}/railties/lib/rails/templates/rails/mailers/email.html.erb`,
  },
  {
    lang: "erb",
    name: "rails-pwa-offline",
    url: `${rails}/railties/lib/rails/generators/rails/app/templates/app/views/pwa/offline.html.erb`,
  },
  {
    lang: "erb",
    name: "rails-rescues-diagnostics",
    url: `${rails}/actionpack/lib/action_dispatch/middleware/templates/rescues/diagnostics.html.erb`,
  },
  {
    lang: "erb",
    name: "rails-rescues-source",
    url: `${rails}/actionpack/lib/action_dispatch/middleware/templates/rescues/_source.html.erb`,
  },
  {
    lang: "erb",
    name: "rails-routes-table",
    url: `${rails}/actionpack/lib/action_dispatch/middleware/templates/routes/_table.html.erb`,
  },
  {
    lang: "erb",
    name: "rails-scaffold-form",
    url: `${rails}/railties/lib/rails/generators/erb/scaffold/templates/_form.html.erb.tt`,
  },
  {
    lang: "erb",
    name: "rails-welcome",
    url: `${rails}/railties/lib/rails/templates/rails/welcome/index.html.erb`,
  },
  { lang: "erb", name: "sample", url: `${samples}/erb.sample` },
  { lang: "gdscript", name: "coverage", text: gdscriptCoverage },
  {
    lang: "gdscript",
    name: "godot-custom-drawing-lines",
    url: `${godotDemos}/2d/custom_drawing/lines.gd`,
  },
  {
    lang: "gdscript",
    name: "godot-ik-fabrik",
    url: `${godotDemos}/3d/ik/addons/sade/ik_fabrik.gd`,
  },
  { lang: "gdscript", name: "godot-midi-piano", url: `${godotDemos}/audio/midi_piano/piano.gd` },
  {
    lang: "gdscript",
    name: "godot-paint-control",
    url: `${godotDemos}/gui/gd_paint/paint_control.gd`,
  },
  { lang: "gdscript", name: "godot-voxel-chunk", url: `${godotDemos}/3d/voxel/world/chunk.gd` },
  {
    lang: "gdscript",
    name: "grammar-example-1",
    url: `${godotVscode}/syntaxes/examples/gdscript1.gd`,
  },
  {
    lang: "gdscript",
    name: "grammar-example-2",
    url: `${godotVscode}/syntaxes/examples/gdscript2.gd`,
  },
  { lang: "gdscript", name: "sample", url: `${samples}/gdscript.sample` },
  { lang: "git-commit", name: "coverage", text: gitCommitCoverage },
  { lang: "git-rebase", name: "coverage", text: gitRebaseCoverage },
  { lang: "go", name: "cobra-command", url: `${cobra}/command.go` },
  { lang: "go", name: "coverage", text: goCoverage },
  { lang: "go", name: "gin-context", url: `${gin}/context.go` },
  { lang: "go", name: "go-json-decode", url: `${golang}/src/encoding/json/decode.go` },
  {
    lang: "go",
    name: "go-printer-declarations",
    url: `${golang}/src/go/printer/testdata/declarations.golden`,
  },
  {
    lang: "go",
    name: "go-printer-go2numbers",
    url: `${golang}/src/go/printer/testdata/go2numbers.golden`,
  },
  { lang: "go", name: "go-slices", url: `${golang}/src/slices/slices.go` },
  { lang: "go", name: "go-sort", url: `${golang}/src/sort/sort.go` },
  { lang: "go", name: "go-test-bug141", url: `${golang}/test/fixedbugs/bug141.go` },
  { lang: "go", name: "go-test-issue15528", url: `${golang}/test/fixedbugs/issue15528.go` },
  {
    lang: "go",
    name: "go-types-typeinst1",
    url: `${golang}/src/internal/types/testdata/check/typeinst1.go`,
  },
  {
    lang: "go",
    name: "go-types-typeparams",
    url: `${golang}/src/internal/types/testdata/check/typeparams.go`,
  },
  {
    lang: "go",
    name: "kubernetes-sets",
    url: `${kubernetes}/staging/src/k8s.io/apimachinery/pkg/util/sets/set.go`,
  },
  { lang: "go", name: "prometheus-storage", url: `${prometheusGo}/storage/interface.go` },
  { lang: "go", name: "sample", url: `${samples}/go.sample` },
  { lang: "go", name: "testify-assertions", url: `${testify}/assert/assertions.go` },
  { lang: "go", name: "viper-viper", url: `${viper}/viper.go` },
  { lang: "go", name: "zap-logger", url: `${zap}/logger.go` },
  {
    lang: "graphql",
    name: "codegen-apollo-tooling",
    url: `${codegen}/dev-test/apollo-tooling/schema.graphql`,
  },
  { lang: "graphql", name: "coverage", text: graphqlCoverage },
  {
    lang: "graphql",
    name: "graphiql-kitchen-sink",
    url: `${graphiql}/packages/codemirror-graphql/src/__tests__/kitchen-sink.graphql`,
  },
  {
    lang: "graphql",
    name: "graphiql-merged-query",
    url: `${graphiql}/packages/graphiql-toolkit/src/graphql-helpers/__tests__/__queries__/mergedQueryWithSchema.graphql`,
  },
  {
    lang: "graphql",
    name: "graphiql-schema-kitchen-sink",
    url: `${graphiql}/packages/codemirror-graphql/src/__tests__/schema-kitchen-sink.graphql`,
  },
  {
    lang: "graphql",
    name: "graphiql-star-wars",
    url: `${graphiql}/packages/graphql-language-service-server/src/__tests__/__schema__/StarWarsSchema.graphql`,
  },
  {
    lang: "graphql",
    name: "graphql-js-kitchen-sink",
    url: `${graphqlJs}/benchmark/kitchen-sink.graphql`,
  },
  { lang: "graphql", name: "interpolation", text: graphqlInterpolation },
  { lang: "graphql", name: "sample", url: `${samples}/graphql.sample` },
  // Shiki's Markdown grammar has no Hack fence, so no Markdown input embeds
  // Hack.
  { lang: "hack", name: "coverage", text: hackCoverage },
  {
    lang: "hack",
    name: "hack-sql-fake-query-planner",
    url: `${hackSqlFake}/src/Query/QueryPlanner.hack`,
  },
  {
    lang: "hack",
    name: "hack-sql-fake-select-test",
    url: `${hackSqlFake}/tests/SelectExpressionTest.php`,
  },
  { lang: "hack", name: "hsl-str-transform", url: `${hhvmHsl}/src/str/transform.php` },
  { lang: "hack", name: "sample", url: `${samples}/hack.sample` },
  { lang: "hack", name: "xhp-lib-basics-test", url: `${hhvmXhpLib}/tests/BasicsTest.hack` },
  { lang: "hack", name: "xhp-lib-element", url: `${hhvmXhpLib}/src/core/Element.hack` },
  // Shiki's Markdown grammar has no HAML fence, so no Markdown input embeds
  // HAML.
  { lang: "haml", name: "coverage", text: hamlCoverage },
  { lang: "haml", name: "filters", text: hamlFilters },
  { lang: "haml", name: "haml-helpers", url: `${haml}/test/haml/templates/helpers.haml` },
  { lang: "haml", name: "haml-just-stuff", url: `${haml}/test/haml/templates/just_stuff.haml` },
  { lang: "haml", name: "haml-real-sample", url: `${haml}/benchmark/etc/real_sample.haml` },
  {
    lang: "haml",
    name: "haml-silent-script",
    url: `${haml}/test/haml/templates/silent_script.haml`,
  },
  { lang: "haml", name: "haml-standard", url: `${haml}/test/haml/templates/standard.haml` },
  {
    lang: "haml",
    name: "haml-whitespace",
    url: `${haml}/test/haml/templates/whitespace_handling.haml`,
  },
  { lang: "haml", name: "invalid-tags", text: hamlInvalidTags },
  { lang: "haml", name: "sample", url: `${samples}/haml.sample` },
  // Shiki's Markdown grammar has no Haskell fence, so no Markdown input
  // embeds Haskell.
  { lang: "haskell", name: "aeson-builder", url: `${aeson}/src/Data/Aeson/Encoding/Builder.hs` },
  { lang: "haskell", name: "aeson-decoding-text", url: `${aeson}/src/Data/Aeson/Decoding/Text.hs` },
  { lang: "haskell", name: "aeson-github", url: `${aeson}/examples/src/GitHub.hs` },
  { lang: "haskell", name: "coverage", text: haskellCoverage },
  { lang: "haskell", name: "sample", url: `${samples}/haskell.sample` },
  // Shiki's Markdown grammar has no HCL fence, so no Markdown input embeds
  // HCL.
  { lang: "hcl", name: "coverage", text: hclCoverage },
  { lang: "hcl", name: "sample", url: `${samples}/hcl.sample` },
  { lang: "hcl", name: "terraform-aws-vpc-flow-logs", url: `${terraformAwsVpc}/vpc-flow-logs.tf` },
  { lang: "hcl", name: "terraform-aws-vpc-main", url: `${terraformAwsVpc}/main.tf` },
  { lang: "hcl", name: "terraform-aws-vpc-outputs", url: `${terraformAwsVpc}/outputs.tf` },
  { lang: "hcl", name: "terraform-aws-vpc-variables", url: `${terraformAwsVpc}/variables.tf` },
  {
    lang: "hcl",
    name: "terragrunt-read-config",
    url: `${terragrunt}/test/fixtures/read-config/full/source.hcl`,
  },
  {
    lang: "hcl",
    name: "terragrunt-stack-deps-tree",
    url: `${terragrunt}/test/fixtures/stacks/stack-deps-tree/live/terragrunt.stack.hcl`,
  },
  { lang: "hlsl", name: "coverage", text: hlslCoverage },
  {
    lang: "hlsl",
    name: "directx-execute-indirect",
    url: `${directxSamples}/Samples/Desktop/D3D12ExecuteIndirect/src/compute.hlsl`,
  },
  {
    lang: "hlsl",
    name: "directx-frustum-ms",
    url: `${directxSamples}/Samples/Desktop/D3D12MeshShaders/src/MeshletCull/FrustumMS.hlsl`,
  },
  {
    lang: "hlsl",
    name: "directx-meshlet-ps",
    url: `${directxSamples}/Samples/Desktop/D3D12MeshShaders/src/DynamicLOD/MeshletPS.hlsl`,
  },
  {
    lang: "hlsl",
    name: "directx-model-viewer-ps",
    url: `${directxSamples}/MiniEngine/Model/Shaders/ModelViewerPS.hlsl`,
  },
  {
    lang: "hlsl",
    name: "directx-present-ps",
    url: `${directxSamples}/Samples/Desktop/D3D12HDR/src/presentPS.hlsl`,
  },
  {
    lang: "hlsl",
    name: "directx-text-vs",
    url: `${directxSamples}/MiniEngine/Core/Shaders/TextVS.hlsl`,
  },
  {
    lang: "hlsl",
    name: "directx-tone-map",
    url: `${directxSamples}/MiniEngine/Core/Shaders/ToneMapCS.hlsl`,
  },
  {
    lang: "hlsl",
    name: "dxsdk-basic-hlsl-fx11",
    url: `${directxSdkSamples}/BasicHLSLFX11/BasicHLSLFX11.fx`,
  },
  {
    lang: "hlsl",
    name: "dxsdk-tutorial13",
    url: `${directxSdkSamples}/Direct3D11TutorialsFX11/Tutorial13/Tutorial13.fx`,
  },
  { lang: "hlsl", name: "sample", url: `${samples}/hlsl.sample` },
  {
    lang: "html",
    name: "bootstrap3-visual-modal",
    url: `${bootstrap3}/js/tests/visual/modal.html`,
  },
  { lang: "html", name: "coverage", text: htmlCoverage },
  { lang: "html", name: "h5bp-404", url: `${h5bp}/src/404.html` },
  { lang: "html", name: "h5bp-index", url: `${h5bp}/src/index.html` },
  { lang: "html", name: "invalid-tags", text: htmlInvalidTags },
  { lang: "html", name: "jquery-delegatetest", url: `${jquery}/test/delegatetest.html` },
  { lang: "html", name: "jquery-qunit-fixture", url: `${jquery}/test/data/qunit-fixture.html` },
  { lang: "html", name: "mathjax-mml-chtml", url: `${mathjaxDemos}/page/mml-chtml.html` },
  { lang: "html", name: "mathjax-tex-mml", url: `${mathjaxDemos}/page/tex-mml.html` },
  { lang: "html", name: "sample", url: `${samples}/html.sample` },
  {
    lang: "html",
    name: "three-animation-keyframes",
    url: `${threeJs}/examples/webgl_animation_keyframes.html`,
  },
  {
    lang: "html",
    name: "three-css3d-periodictable",
    url: `${threeJs}/examples/css3d_periodictable.html`,
  },
  {
    lang: "html",
    name: "three-geometry-colors",
    url: `${threeJs}/examples/webgl_geometry_colors.html`,
  },
  { lang: "html", name: "three-loader-gltf", url: `${threeJs}/examples/webgl_loader_gltf.html` },
  { lang: "html", name: "todomvc-backbone", url: `${todomvc}/examples/backbone/index.html` },
  { lang: "html", name: "todomvc-jquery", url: `${todomvc}/examples/jquery/index.html` },
  { lang: "html", name: "todomvc-knockoutjs", url: `${todomvc}/examples/knockoutjs/index.html` },
  { lang: "html", name: "todomvc-lit", url: `${todomvc}/examples/lit/index.html` },
  { lang: "html", name: "todomvc-polymer", url: `${todomvc}/examples/polymer/index.html` },
  {
    lang: "html",
    name: "wpt-document-foreign-01",
    url: `${wpt}/html/syntax/parsing/Document.getElementsByTagName-foreign-01.html`,
  },
  {
    lang: "html",
    name: "wpt-document-foreign-02",
    url: `${wpt}/html/syntax/parsing/Document.getElementsByTagName-foreign-02.html`,
  },
  {
    lang: "html",
    name: "wpt-element-foreign-02",
    url: `${wpt}/html/syntax/parsing/Element.getElementsByTagName-foreign-02.html`,
  },
  {
    lang: "html",
    name: "wpt-html-integration-point",
    url: `${wpt}/html/syntax/parsing/html-integration-point.html`,
  },
  {
    lang: "html",
    name: "wpt-inline-event-handler",
    url: `${wpt}/html/semantics/scripting-1/the-script-element/module/dynamic-import/inline-event-handler.html`,
  },
  { lang: "html", name: "wpt-math-parse01", url: `${wpt}/html/syntax/parsing/math-parse01.html` },
  {
    lang: "html",
    name: "wpt-script-noembed-noframes",
    url: `${wpt}/html/semantics/scripting-1/the-script-element/script-noembed-noframes-iframe.xhtml`,
  },
  {
    lang: "html",
    name: "wpt-script-type-language-xhtml",
    url: `${wpt}/html/semantics/scripting-1/the-script-element/script-type-and-language-js-xhtml.xhtml`,
  },
  {
    lang: "html",
    name: "wpt-svg-scripted-element",
    url: `${wpt}/svg/struct/scripted/element.html`,
  },
  {
    lang: "html",
    name: "wpt-text-clip-path-transform",
    url: `${wpt}/svg/painting/text-clip-path-transform.html`,
  },
  {
    lang: "html",
    name: "wpt-unclosed-svg-script",
    url: `${wpt}/html/syntax/parsing/unclosed-svg-script.html`,
  },
  { lang: "html-derivative", name: "coverage", text: htmlDerivativeCoverage },
  {
    lang: "html-derivative",
    name: "vue-classic-grid",
    url: `${vue}/packages/vue/examples/classic/grid.html`,
  },
  {
    lang: "html-derivative",
    name: "vue-classic-todomvc",
    url: `${vue}/packages/vue/examples/classic/todomvc.html`,
  },
  {
    lang: "html-derivative",
    name: "vue-commits",
    url: `${vue}/packages/vue/examples/composition/commits.html`,
  },
  {
    lang: "html-derivative",
    name: "vue-grid",
    url: `${vue}/packages/vue/examples/composition/grid.html`,
  },
  {
    lang: "html-derivative",
    name: "vue-hydration-visible",
    url: `${vue}/packages/vue/__tests__/e2e/hydration-strat-visible.html`,
  },
  {
    lang: "html-derivative",
    name: "vue-markdown",
    url: `${vue}/packages/vue/examples/composition/markdown.html`,
  },
  {
    lang: "html-derivative",
    name: "vue-modal",
    url: `${vue}/packages/vue/examples/transition/modal.html`,
  },
  {
    lang: "html-derivative",
    name: "vue-svg",
    url: `${vue}/packages/vue/examples/composition/svg.html`,
  },
  {
    lang: "html-derivative",
    name: "vue-todomvc",
    url: `${vue}/packages/vue/examples/composition/todomvc.html`,
  },
  {
    lang: "html-derivative",
    name: "vue-transition-list",
    url: `${vue}/packages/vue/examples/transition/list.html`,
  },
  {
    lang: "html-derivative",
    name: "vue-tree",
    url: `${vue}/packages/vue/examples/composition/tree.html`,
  },
  { lang: "ini", name: "black-tox", url: `${black}/tox.ini` },
  { lang: "ini", name: "coverage", text: iniCoverage },
  { lang: "ini", name: "django-tox", url: `${django}/tox.ini` },
  { lang: "ini", name: "kafka-consumer", url: `${kafka}/config/consumer.properties` },
  { lang: "ini", name: "kafka-server", url: `${kafka}/config/server.properties` },
  { lang: "ini", name: "pytest-tox", url: `${pytest}/tox.ini` },
  { lang: "ini", name: "sample", url: `${samples}/ini.sample` },
  { lang: "ini", name: "sqlalchemy-tox", url: `${sqlalchemy}/tox.ini` },
  { lang: "ini", name: "tomcat-catalina", url: `${tomcat}/conf/catalina.properties` },
  {
    lang: "java",
    name: "commons-lang-range",
    url: `${commonsLang}/src/main/java/org/apache/commons/lang3/Range.java`,
  },
  {
    lang: "java",
    name: "commons-lang-validate",
    url: `${commonsLang}/src/main/java/org/apache/commons/lang3/Validate.java`,
  },
  { lang: "java", name: "coverage", text: javaCoverage },
  {
    lang: "java",
    name: "google-java-format-b380299722",
    url: `${googleJavaFormat}/B380299722.input`,
  },
  { lang: "java", name: "google-java-format-i574", url: `${googleJavaFormat}/I574.input` },
  {
    lang: "java",
    name: "google-java-format-lambda-hug",
    url: `${googleJavaFormat}/LambdaHug.input`,
  },
  { lang: "java", name: "google-java-format-m1", url: `${googleJavaFormat}/M1.input` },
  {
    lang: "java",
    name: "gson-gson",
    url: `${gson}/gson/src/main/java/com/google/gson/Gson.java`,
  },
  {
    lang: "java",
    name: "gson-json-reader",
    url: `${gson}/gson/src/main/java/com/google/gson/stream/JsonReader.java`,
  },
  {
    lang: "java",
    name: "guava-immutable-list",
    url: `${guava}/guava/src/com/google/common/collect/ImmutableList.java`,
  },
  {
    lang: "java",
    name: "guava-preconditions",
    url: `${guava}/guava/src/com/google/common/base/Preconditions.java`,
  },
  {
    lang: "java",
    name: "rewrite-switch-patterns",
    url: `${rewrite}/rewrite-java-tck/src/main/java/org/openrewrite/java/tree/SwitchPatternMatchingTest.java`,
  },
  { lang: "java", name: "sample", url: `${samples}/java.sample` },
  { lang: "javascript", name: "axios-xhr", url: `${axios}/lib/adapters/xhr.js` },
  { lang: "javascript", name: "coverage", text: typescriptCoverage },
  { lang: "javascript", name: "express-application", url: `${express}/lib/application.js` },
  { lang: "javascript", name: "express-response", url: `${express}/lib/response.js` },
  { lang: "javascript", name: "sample", url: `${samples}/javascript.sample` },
  {
    lang: "javascript",
    name: "tsc-await-using-declarations-11",
    url: `${typescriptTests}/conformance/statements/VariableStatements/usingDeclarations/awaitUsingDeclarations.11.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-check-merged-global-umdsymbol",
    url: `${typescriptTests}/compiler/checkMergedGlobalUMDSymbol.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-contextual-type-caching",
    url: `${typescriptTests}/compiler/contextualTypeCaching.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-contravariant-only-inference-from-annotated-function-js",
    url: `${typescriptTests}/compiler/contravariantOnlyInferenceFromAnnotatedFunctionJs.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-declaration-emit-higher-order-retained-generics",
    url: `${typescriptTests}/compiler/declarationEmitHigherOrderRetainedGenerics.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-divergent-accessors-types7",
    url: `${typescriptTests}/compiler/divergentAccessorsTypes7.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-fix-signature-caching",
    url: `${typescriptTests}/conformance/fixSignatureCaching.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-jsdoc-disallowed-in-typescript",
    url: `${typescriptTests}/conformance/jsdoc/jsdocDisallowedInTypescript.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-jsx-namespace-prefix-in-name",
    url: `${typescriptTests}/compiler/jsxNamespacePrefixInName.tsx`,
  },
  {
    lang: "javascript",
    name: "tsc-parserharness",
    url: `${typescriptTests}/conformance/parser/ecmascript5/RealWorld/parserharness.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-plain-jsgrammar-errors",
    url: `${typescriptTests}/conformance/salsa/plainJSGrammarErrors.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-source-map-validation-statements",
    url: `${typescriptTests}/compiler/sourceMapValidationStatements.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-tsx-react-emit-entities",
    url: `${typescriptTests}/conformance/jsx/tsxReactEmitEntities.tsx`,
  },
  {
    lang: "javascript",
    name: "tsc-variadic-tuples1",
    url: `${typescriptTests}/conformance/types/tuple/variadicTuples1.ts`,
  },
  {
    lang: "javascript",
    name: "tsc-yield-expression-inner-comment-emit",
    url: `${typescriptTests}/compiler/yieldExpressionInnerCommentEmit.ts`,
  },
  { lang: "jinja", name: "coverage", text: jinjaCoverage },
  {
    lang: "jinja",
    name: "hypothesis-annotation-card",
    url: `${hypothesis}/h/templates/includes/annotation_card.html.jinja2`,
  },
  { lang: "jinja", name: "hypothesis-help", url: `${hypothesis}/h/templates/help.html.jinja2` },
  {
    lang: "jinja",
    name: "hypothesis-navbar",
    url: `${hypothesis}/h/templates/includes/navbar.html.jinja2`,
  },
  {
    lang: "jinja",
    name: "hypothesis-users",
    url: `${hypothesis}/h/templates/admin/users.html.jinja2`,
  },
  { lang: "jinja", name: "jinjahtml-conf", url: `${jinjahtml}/examples/testing.conf.j2` },
  { lang: "jinja", name: "jinjahtml-service", url: `${jinjahtml}/examples/testing.service.j2` },
  { lang: "jinja", name: "jinjahtml-testing", url: `${jinjahtml}/examples/testing.jinja` },
  {
    lang: "jinja",
    name: "mkdocs-material-nav-item",
    url: `${mkdocsMaterial}/src/templates/partials/nav-item.html`,
  },
  { lang: "jinja", name: "sample", url: `${samples}/jinja.sample` },
  { lang: "json", name: "coverage", text: jsonCoverage },
  { lang: "json", name: "sample", url: `${samples}/json.sample` },
  {
    lang: "json",
    name: "vscode-typescript-grammar",
    url: `${vscode}/extensions/typescript-basics/syntaxes/TypeScript.tmLanguage.json`,
  },
  { lang: "json", name: "vue-package", url: `${vue}/package.json` },
  { lang: "json", name: "zod-package", url: `${zod}/packages/zod/package.json` },
  { lang: "json5", name: "coverage", text: json5Coverage },
  { lang: "jsonc", name: "coverage", text: jsoncCoverage },
  { lang: "jsonc", name: "sample", url: `${samples}/jsonc.sample` },
  { lang: "jsonc", name: "vscode-launch", url: `${vscode}/.vscode/launch.json` },
  { lang: "jsonl", name: "coverage", text: jsonlCoverage },
  { lang: "jsonl", name: "rag-output", url: `${rag}/output.jsonl` },
  { lang: "jsonl", name: "rag-output-50", url: `${rag}/output-50.jsonl` },
  { lang: "jsonl", name: "sample", url: `${samples}/jsonl.sample` },
  { lang: "jsx", name: "coverage", text: typescriptCoverage },
  { lang: "jsx", name: "preact-keys", url: `${preact}/test/browser/keys.test.jsx` },
  { lang: "jsx", name: "preact-render", url: `${preact}/compat/test/browser/render.test.jsx` },
  { lang: "jsx", name: "sample", url: `${samples}/jsx.sample` },
  {
    lang: "jsx",
    name: "tsc-arbitrary-module-namespace-identifiers-syntax",
    url: `${typescriptTests}/conformance/es2022/arbitraryModuleNamespaceIdentifiers/arbitraryModuleNamespaceIdentifiers_syntax.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-async-with-var-shadowing-es6",
    url: `${typescriptTests}/conformance/async/es6/asyncWithVarShadowing_es6.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-await-using-declarations-1",
    url: `${typescriptTests}/conformance/statements/VariableStatements/usingDeclarations/awaitUsingDeclarations.1.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-checker-initialization-crash",
    url: `${typescriptTests}/compiler/checkerInitializationCrash.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-computed-property-names-contextual-type6-es5",
    url: `${typescriptTests}/conformance/es6/computedProperties/computedPropertyNamesContextualType6_ES5.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-contravariant-only-inference-from-annotated-function-js",
    url: `${typescriptTests}/compiler/contravariantOnlyInferenceFromAnnotatedFunctionJs.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-control-flow-optional-chain",
    url: `${typescriptTests}/conformance/controlFlow/controlFlowOptionalChain.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-correlated-unions",
    url: `${typescriptTests}/compiler/correlatedUnions.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-declaration-emit-binding-patterns-unused",
    url: `${typescriptTests}/compiler/declarationEmitBindingPatternsUnused.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-declaration-emit-higher-order-retained-generics",
    url: `${typescriptTests}/compiler/declarationEmitHigherOrderRetainedGenerics.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-divergent-accessors-types7",
    url: `${typescriptTests}/compiler/divergentAccessorsTypes7.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-fix-signature-caching",
    url: `${typescriptTests}/conformance/fixSignatureCaching.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-jsdoc-disallowed-in-typescript",
    url: `${typescriptTests}/conformance/jsdoc/jsdocDisallowedInTypescript.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-jsx-complex-signature-has-applicability-error",
    url: `${typescriptTests}/compiler/jsxComplexSignatureHasApplicabilityError.tsx`,
  },
  {
    lang: "jsx",
    name: "tsc-jsx-namespace-prefix-in-name",
    url: `${typescriptTests}/compiler/jsxNamespacePrefixInName.tsx`,
  },
  {
    lang: "jsx",
    name: "tsc-parserharness",
    url: `${typescriptTests}/conformance/parser/ecmascript5/RealWorld/parserharness.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-source-map-validation-statements",
    url: `${typescriptTests}/compiler/sourceMapValidationStatements.ts`,
  },
  {
    lang: "jsx",
    name: "tsc-tsx-react-emit-entities",
    url: `${typescriptTests}/conformance/jsx/tsxReactEmitEntities.tsx`,
  },
  {
    lang: "jsx",
    name: "tsc-yield-expression-inner-comment-emit",
    url: `${typescriptTests}/compiler/yieldExpressionInnerCommentEmit.ts`,
  },
  { lang: "julia", name: "base-abstractset", url: `${julia}/base/abstractset.jl` },
  { lang: "julia", name: "base-sort", url: `${julia}/base/sort.jl` },
  { lang: "julia", name: "coverage", text: juliaCoverage },
  { lang: "julia", name: "sample", url: `${samples}/julia.sample` },
  { lang: "julia", name: "strings-util", url: `${julia}/base/strings/util.jl` },
  { lang: "kdl", name: "coverage", text: kdlCoverage },
  {
    lang: "kotlin",
    name: "coroutines-produce",
    url: `${coroutines}/kotlinx-coroutines-core/common/src/channels/Produce.kt`,
  },
  {
    lang: "kotlin",
    name: "coroutines-state-flow",
    url: `${coroutines}/kotlinx-coroutines-core/common/src/flow/StateFlow.kt`,
  },
  { lang: "kotlin", name: "coverage", text: kotlinCoverage },
  {
    lang: "kotlin",
    name: "exposed-op",
    url: `${exposed}/exposed-core/src/main/kotlin/org/jetbrains/exposed/v1/core/Op.kt`,
  },
  {
    lang: "kotlin",
    name: "ktor-logging",
    url: `${ktor}/ktor-client/ktor-client-plugins/ktor-client-logging/common/src/io/ktor/client/plugins/logging/Logging.kt`,
  },
  {
    lang: "kotlin",
    name: "moshi-util",
    url: `${moshi}/moshi/src/main/java/com/squareup/moshi/internal/Util.kt`,
  },
  {
    lang: "kotlin",
    name: "okhttp-build",
    url: `${okhttp}/okhttp/build.gradle.kts`,
  },
  {
    lang: "kotlin",
    name: "okhttp-cookie",
    url: `${okhttp}/okhttp/src/commonJvmAndroid/kotlin/okhttp3/Cookie.kt`,
  },
  {
    lang: "kotlin",
    name: "okhttp-request",
    url: `${okhttp}/okhttp/src/commonJvmAndroid/kotlin/okhttp3/Request.kt`,
  },
  { lang: "kotlin", name: "sample", url: `${samples}/kotlin.sample` },
  {
    lang: "kotlin",
    name: "serialization-json",
    url: `${kotlinxSerialization}/formats/json/commonMain/src/kotlinx/serialization/json/Json.kt`,
  },
  {
    lang: "kotlin",
    name: "turbine-flow-test",
    url: `${turbine}/src/commonTest/kotlin/app/cash/turbine/FlowTest.kt`,
  },
  { lang: "latex", name: "coverage", text: latexCoverage },
  {
    lang: "latex",
    name: "latex-basics-33-wordref",
    url: `${latexBasics}/test/colorize-fixtures/33-wordref.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-basic-commands",
    url: `${latexBasics}/test/colorize-fixtures/basic-commands.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-basic-envs",
    url: `${latexBasics}/test/colorize-fixtures/basic-envs.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-basics",
    url: `${latexBasics}/test/colorize-fixtures/basics.dtx`,
  },
  {
    lang: "latex",
    name: "latex-basics-beamer",
    url: `${latexBasics}/test/colorize-fixtures/beamer.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-cite",
    url: `${latexBasics}/test/colorize-fixtures/cite.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-asy",
    url: `${latexBasics}/test/colorize-fixtures/code-asy.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-cpp",
    url: `${latexBasics}/test/colorize-fixtures/code-cpp.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-css",
    url: `${latexBasics}/test/colorize-fixtures/code-css.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-html",
    url: `${latexBasics}/test/colorize-fixtures/code-html.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-java",
    url: `${latexBasics}/test/colorize-fixtures/code-java.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-jl",
    url: `${latexBasics}/test/colorize-fixtures/code-jl.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-js",
    url: `${latexBasics}/test/colorize-fixtures/code-js.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-lua",
    url: `${latexBasics}/test/colorize-fixtures/code-lua.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-py",
    url: `${latexBasics}/test/colorize-fixtures/code-py.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-rb",
    url: `${latexBasics}/test/colorize-fixtures/code-rb.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-ts",
    url: `${latexBasics}/test/colorize-fixtures/code-ts.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-xml",
    url: `${latexBasics}/test/colorize-fixtures/code-xml.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-code-yaml",
    url: `${latexBasics}/test/colorize-fixtures/code-yaml.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-hyperref-cmds",
    url: `${latexBasics}/test/colorize-fixtures/hyperref-cmds.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-minted",
    url: `${latexBasics}/test/colorize-fixtures/minted.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-new-commands",
    url: `${latexBasics}/test/colorize-fixtures/new-commands.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-robust-externalize",
    url: `${latexBasics}/test/colorize-fixtures/robust-externalize.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-songs",
    url: `${latexBasics}/test/colorize-fixtures/songs.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-terminal",
    url: `${latexBasics}/test/colorize-fixtures/terminal.tex`,
  },
  {
    lang: "latex",
    name: "latex-basics-tikz",
    url: `${latexBasics}/test/colorize-fixtures/tikz.tex`,
  },
  { lang: "latex", name: "sample", url: `${samples}/latex.sample` },
  { lang: "less", name: "antd-button-mixin", url: `${antd}/components/button/style/mixin.less` },
  {
    lang: "less",
    name: "antd-color-palette",
    url: `${antd}/components/style/color/colorPalette.less`,
  },
  {
    lang: "less",
    name: "antd-compact-item",
    url: `${antd}/components/style/mixins/compact-item.less`,
  },
  { lang: "less", name: "antd-customize", url: `${antd}/components/style/mixins/customize.less` },
  { lang: "less", name: "bootstrap3-forms", url: `${bootstrap3}/less/forms.less` },
  {
    lang: "less",
    name: "bootstrap3-mixins-buttons",
    url: `${bootstrap3}/less/mixins/buttons.less`,
  },
  {
    lang: "less",
    name: "bootstrap3-mixins-gradients",
    url: `${bootstrap3}/less/mixins/gradients.less`,
  },
  {
    lang: "less",
    name: "bootstrap3-mixins-grid-framework",
    url: `${bootstrap3}/less/mixins/grid-framework.less`,
  },
  { lang: "less", name: "bootstrap3-navbar", url: `${bootstrap3}/less/navbar.less` },
  { lang: "less", name: "bootstrap3-variables", url: `${bootstrap3}/less/variables.less` },
  { lang: "less", name: "coverage", text: lessCoverage },
  {
    lang: "less",
    name: "lessjs-at-rules",
    url: `${lessjs}/packages/test-data/tests-unit/at-rules/at-rules.less`,
  },
  {
    lang: "less",
    name: "lessjs-at-rules-compressed",
    url: `${lessjs}/packages/test-data/tests-config/at-rules-compressed/at-rules-compressed.less`,
  },
  {
    lang: "less",
    name: "lessjs-container",
    url: `${lessjs}/packages/test-data/tests-unit/container/container.less`,
  },
  {
    lang: "less",
    name: "lessjs-css-3",
    url: `${lessjs}/packages/test-data/tests-unit/css-3/css-3.less`,
  },
  {
    lang: "less",
    name: "lessjs-extract-and-length",
    url: `${lessjs}/packages/test-data/tests-unit/extract-and-length/extract-and-length.less`,
  },
  {
    lang: "less",
    name: "lessjs-functions",
    url: `${lessjs}/packages/test-data/tests-unit/functions/functions.less`,
  },
  {
    lang: "less",
    name: "lessjs-functions-each",
    url: `${lessjs}/packages/test-data/tests-unit/functions-each/functions-each.less`,
  },
  {
    lang: "less",
    name: "lessjs-import-reference",
    url: `${lessjs}/packages/test-data/tests-unit/import/import/import-reference.less`,
  },
  {
    lang: "less",
    name: "lessjs-math-strict",
    url: `${lessjs}/packages/test-data/tests-config/math-strict/css.less`,
  },
  {
    lang: "less",
    name: "lessjs-merge",
    url: `${lessjs}/packages/test-data/tests-unit/merge/merge.less`,
  },
  {
    lang: "less",
    name: "lessjs-selectors",
    url: `${lessjs}/packages/test-data/tests-unit/selectors/selectors.less`,
  },
  {
    lang: "less",
    name: "lessjs-sourcemaps-comprehensive",
    url: `${lessjs}/packages/test-data/tests-config/sourcemaps/comprehensive/comprehensive.less`,
  },
  {
    lang: "less",
    name: "lessjs-urls",
    url: `${lessjs}/packages/test-data/tests-unit/urls/urls.less`,
  },
  { lang: "less", name: "sample", url: `${samples}/less.sample` },
  { lang: "log", name: "coverage", text: logCoverage },
  { lang: "lua", name: "coverage", text: luaCoverage },
  { lang: "lua", name: "inspect", url: `${inspectLua}/inspect.lua` },
  { lang: "lua", name: "json", url: `${jsonLua}/json.lua` },
  { lang: "lua", name: "lua-literals", url: `${lua}/testes/literals.lua` },
  { lang: "lua", name: "lua-locals", url: `${lua}/testes/locals.lua` },
  { lang: "lua", name: "luals-basic", url: `${luaLanguageServer}/meta/template/basic.lua` },
  { lang: "lua", name: "luals-string", url: `${luaLanguageServer}/meta/template/string.lua` },
  { lang: "lua", name: "luals-table", url: `${luaLanguageServer}/meta/template/table.lua` },
  { lang: "lua", name: "luarocks-util", url: `${luarocks}/src/luarocks/core/util.lua` },
  { lang: "lua", name: "lume", url: `${lume}/lume.lua` },
  { lang: "lua", name: "penlight-stringx", url: `${penlight}/lua/pl/stringx.lua` },
  { lang: "lua", name: "sample", url: `${samples}/lua.sample` },
  { lang: "make", name: "cjson", url: `${cjson}/Makefile` },
  { lang: "make", name: "coverage", text: makeCoverage },
  { lang: "make", name: "helm", url: `${helm}/Makefile` },
  { lang: "make", name: "minikube", url: `${minikube}/Makefile` },
  { lang: "make", name: "moby", url: `${moby}/Makefile` },
  { lang: "make", name: "node", url: `${nodejs}/Makefile` },
  { lang: "make", name: "nvm", url: `${nvmMake}/Makefile` },
  { lang: "make", name: "prometheus-common", url: `${prometheus}/Makefile.common` },
  { lang: "make", name: "sample", url: `${samples}/make.sample` },
  { lang: "make", name: "zlib", url: `${zlib}/Makefile.in` },
  {
    lang: "markdown",
    name: "argument-parser-declaring-arguments",
    url: `${argumentParser}/Sources/ArgumentParser/Documentation.docc/Articles/DeclaringArguments.md`,
  },
  {
    lang: "markdown",
    name: "argument-parser-getting-started",
    url: `${argumentParser}/Sources/ArgumentParser/Documentation.docc/Articles/GettingStarted.md`,
  },
  { lang: "markdown", name: "benchmark-user-guide", url: `${benchmark}/docs/user_guide.md` },
  {
    lang: "markdown",
    name: "black-other-tools",
    url: `${black}/docs/guides/using_black_with_other_tools.md`,
  },
  {
    lang: "markdown",
    name: "book-ownership",
    url: `${book}/src/ch04-01-what-is-ownership.md`,
  },
  {
    lang: "markdown",
    name: "book-strings",
    url: `${book}/src/ch08-02-strings.md`,
  },
  {
    lang: "markdown",
    name: "cargo-release",
    url: `${cargo}/doc/contrib/src/process/release.md`,
  },
  { lang: "markdown", name: "catch2-tutorial", url: `${catch2}/docs/tutorial.md` },
  { lang: "markdown", name: "cjson-readme", url: `${cjson}/README.md` },
  { lang: "markdown", name: "clap-readme", url: `${clap}/README.md` },
  { lang: "markdown", name: "click-man-readme", url: `${clickMan}/README.md` },
  { lang: "markdown", name: "cobra-user-guide", url: `${cobra}/site/content/user_guide.md` },
  // CoffeeScript fences, which Markdown hands to the TextMate engine.
  {
    lang: "markdown",
    name: "coffeescript-classes",
    url: `${coffeescript}/documentation/sections/breaking_changes_classes.md`,
  },
  {
    lang: "markdown",
    name: "coffeescript-super-this",
    url: `${coffeescript}/documentation/sections/breaking_changes_super_this.md`,
  },
  { lang: "markdown", name: "coverage", text: markdownCoverage },
  { lang: "markdown", name: "dart-args-readme", url: `${dartCore}/pkgs/args/README.md` },
  { lang: "markdown", name: "dart-http-readme", url: `${dartHttp}/pkgs/http/README.md` },
  { lang: "markdown", name: "device-virtual-readme", url: `${deviceVirtual}/README.md` },
  { lang: "markdown", name: "devise-readme", url: `${devise}/README.md` },
  { lang: "markdown", name: "eslint-mcp", url: `${eslint}/docs/src/use/mcp.md` },
  {
    lang: "markdown",
    name: "eslint-no-restricted-imports",
    url: `${eslint}/docs/src/rules/no-restricted-imports.md`,
  },
  { lang: "markdown", name: "fastapi-docker", url: `${fastapi}/docs/en/docs/deployment/docker.md` },
  { lang: "markdown", name: "fastapi-readme", url: `${fastapi}/README.md` },
  { lang: "markdown", name: "gin-readme", url: `${gin}/README.md` },
  { lang: "markdown", name: "gson-user-guide", url: `${gson}/UserGuide.md` },
  { lang: "markdown", name: "highlightjs-readme", url: `${highlightjs}/README.md` },
  { lang: "markdown", name: "httparser-readme", url: `${httparser}/README.md` },
  { lang: "markdown", name: "invalid-tags", text: markdownInvalidTags },
  { lang: "markdown", name: "javapoet-readme", url: `${javapoet}/README.md` },
  {
    lang: "markdown",
    name: "jekyll-front-matter",
    url: `${jekyll}/docs/_docs/front-matter.md`,
  },
  { lang: "markdown", name: "julia-functions", url: `${julia}/doc/src/manual/functions.md` },
  { lang: "markdown", name: "julia-strings", url: `${julia}/doc/src/manual/strings.md` },
  {
    lang: "markdown",
    name: "kingfisher-common-tasks-cache",
    url: `${kingfisher}/Sources/Documentation.docc/CommonTasks/CommonTasks_Cache.md`,
  },
  {
    lang: "markdown",
    name: "knex-schema-builder",
    url: `${knex}/docs/src/guide/schema-builder.md`,
  },
  { lang: "markdown", name: "ky-readme", url: `${ky}/readme.md` },
  { lang: "markdown", name: "latexrun-readme", url: `${latexrun}/README.md` },
  { lang: "markdown", name: "less-pop", text: markdownLessPop },
  {
    lang: "markdown",
    name: "markdownlint-blanks-around-headings-arrays",
    url: `${markdownlint}/test/blanks-around-headings-arrays.md`,
  },
  {
    lang: "markdown",
    name: "markdownlint-link-style-autolink-only",
    url: `${markdownlint}/test/link-style-autolink-only.md`,
  },
  {
    lang: "markdown",
    name: "next-with-docker-export-readme",
    url: `${nextjs}/examples/with-docker-export-output/README.md`,
  },
  {
    lang: "markdown",
    name: "next-with-docker-readme",
    url: `${nextjs}/examples/with-docker/README.md`,
  },
  { lang: "markdown", name: "nvm-readme", url: `${nvm}/README.md` },
  { lang: "markdown", name: "perl-heredoc-tags-1", text: markdownPerlHeredocTags1 },
  { lang: "markdown", name: "perl-heredoc-tags-2", text: markdownPerlHeredocTags2 },
  { lang: "markdown", name: "pgvector-readme", url: `${pgvector}/README.md` },
  { lang: "markdown", name: "php-fence", text: markdownPhpFence },
  { lang: "markdown", name: "poetry-faq", url: `${poetry}/docs/faq.md` },
  {
    lang: "markdown",
    name: "powershell-releasing",
    url: `${powershell}/docs/maintainers/releasing.md`,
  },
  {
    lang: "markdown",
    name: "powershell-windows-build",
    url: `${powershell}/docs/building/windows-core.md`,
  },
  { lang: "markdown", name: "preact-readme", url: `${preact}/README.md` },
  { lang: "markdown", name: "prettier-plugins", url: `${prettier}/docs/plugins.md` },
  { lang: "markdown", name: "pyenv-readme", url: `${pyenv}/README.md` },
  { lang: "markdown", name: "rack-readme", url: `${rack}/README.md` },
  { lang: "markdown", name: "rich-readme", url: `${rich}/README.md` },
  { lang: "markdown", name: "sample", url: `${samples}/markdown.sample` },
  { lang: "markdown", name: "scala3-enums", url: `${scala3}/docs/_docs/reference/enums/enums.md` },
  {
    lang: "markdown",
    name: "scala3-givens",
    url: `${scala3}/docs/_docs/reference/contextual/givens.md`,
  },
  { lang: "markdown", name: "serde-readme", url: `${serde}/README.md` },
  {
    lang: "markdown",
    name: "shadcn-data-table",
    url: `${shadcn}/apps/v4/content/docs/components/radix/data-table.mdx`,
  },
  {
    lang: "markdown",
    name: "shadcn-message-scroller",
    url: `${shadcn}/apps/v4/content/docs/components/radix/message-scroller.mdx`,
  },
  { lang: "markdown", name: "tokio-readme", url: `${tokio}/README.md` },
  {
    lang: "markdown",
    name: "traefik-docker",
    url: `${traefik}/docs/content/getting-started/docker.md`,
  },
  { lang: "markdown", name: "typeorm-indexes", url: `${typeorm}/docs/docs/indexes.md` },
  {
    lang: "markdown",
    name: "unity-assertions",
    url: `${unity}/docs/UnityAssertionsReference.md`,
  },
  {
    lang: "markdown",
    name: "unity-getting-started",
    url: `${unity}/docs/UnityGettingStartedGuide.md`,
  },
  {
    lang: "markdown",
    name: "vite-api-plugin",
    url: `${vite}/docs/guide/api-plugin.md`,
  },
  {
    lang: "markdown",
    name: "vite-features",
    url: `${vite}/docs/guide/features.md`,
  },
  { lang: "markdown", name: "vite-ssr", url: `${vite}/docs/guide/ssr.md` },
  {
    lang: "markdown",
    name: "vitepress-runtime-api",
    url: `${vitepress}/docs/en/reference/runtime-api.md`,
  },
  {
    lang: "markdown",
    name: "vitest-migration-jest",
    url: `${vitest}/docs/guide/migration/jest.md`,
  },
  { lang: "markdown", name: "vue-fence", text: markdownVueFence },
  {
    lang: "markdown",
    name: "zod-api",
    url: `${zod}/packages/docs/content/api.mdx`,
  },
  {
    lang: "markdown",
    name: "zod-readme",
    url: `${zod}/packages/zod/README.md`,
  },
  // MATLAB runs on the TextMate engine.
  { lang: "matlab", name: "chebfun-chebop", url: `${chebfun}/@chebop/chebop.m` },
  { lang: "matlab", name: "chebfun-feval", url: `${chebfun}/@chebfun/feval.m` },
  { lang: "matlab", name: "chebfun-plus", url: `${chebfun}/@chebfun/plus.m` },
  { lang: "matlab", name: "chebfun-roots", url: `${chebfun}/@chebfun/roots.m` },
  { lang: "matlab", name: "chebfun-sum", url: `${chebfun}/@chebfun/sum.m` },
  { lang: "matlab", name: "coverage", text: matlabCoverage },
  {
    lang: "matlab",
    name: "grammar-arguments-block",
    url: `${matlabGrammar}/test/t13ArgumentsBlock.m`,
  },
  {
    lang: "matlab",
    name: "grammar-property-validation",
    url: `${matlabGrammar}/test/t08PropertyValidation.m`,
  },
  { lang: "matlab", name: "sample", url: `${samples}/matlab.sample` },
  // Shiki's Markdown grammar has no Mermaid fence, so no Markdown input
  // embeds Mermaid.
  {
    lang: "mermaid",
    name: "api-sequence",
    url: `${mermaid}/docs/diagrams/mermaid-api-sequence.mmd`,
  },
  { lang: "mermaid", name: "coverage", text: mermaidCoverage },
  {
    lang: "mermaid",
    name: "flowchart-code-flow",
    url: `${mermaid}/docs/diagrams/flowchart-code-flow.mmd`,
  },
  {
    lang: "mermaid",
    name: "mindmap-sequence",
    url: `${mermaid}/docs/diagrams/mindmap-implementation-sequence.mmd`,
  },
  { lang: "mermaid", name: "sample", url: `${samples}/mermaid.sample` },
  // Shiki's Markdown grammar has no Nix fence, so no Markdown input embeds Nix.
  { lang: "nix", name: "coverage", text: nixCoverage },
  { lang: "nix", name: "home-manager-flake", url: `${homeManager}/flake.nix` },
  { lang: "nix", name: "home-manager-tmux", url: `${homeManager}/modules/programs/tmux.nix` },
  { lang: "nix", name: "nixpkgs-lists", url: `${nixpkgs}/lib/lists.nix` },
  { lang: "nix", name: "nixpkgs-ripgrep", url: `${nixpkgs}/pkgs/by-name/ri/ripgrep/package.nix` },
  { lang: "nix", name: "sample", url: `${samples}/nix.sample` },
  // Shiki's Markdown grammar has no Nushell fence, so no Markdown input embeds Nushell.
  { lang: "nushell", name: "coverage", text: nushellCoverage },
  // Objective-C has a hand lexer.
  {
    lang: "objective-c",
    name: "afnetworking-http-session-manager",
    url: `${afnetworking}/AFNetworking/AFHTTPSessionManager.h`,
  },
  {
    lang: "objective-c",
    name: "afnetworking-url-session-manager",
    url: `${afnetworking}/AFNetworking/AFURLSessionManager.m`,
  },
  { lang: "objective-c", name: "coverage", text: objectiveCCoverage },
  {
    lang: "objective-c",
    name: "masonry-constraint-maker",
    url: `${masonry}/Masonry/MASConstraintMaker.m`,
  },
  { lang: "objective-c", name: "mbprogresshud", url: `${mbProgressHud}/MBProgressHUD.m` },
  { lang: "objective-c", name: "sample", url: `${samples}/objective-c.sample` },
  {
    lang: "objective-c",
    name: "sdwebimage-graphics-image-renderer",
    url: `${sdwebimage}/SDWebImage/Core/SDGraphicsImageRenderer.m`,
  },
  {
    lang: "objective-c",
    name: "sdwebimage-image-cache",
    url: `${sdwebimage}/SDWebImage/Core/SDImageCache.h`,
  },
  {
    lang: "objective-c",
    name: "sdwebimage-manager",
    url: `${sdwebimage}/SDWebImage/Core/SDWebImageManager.m`,
  },
  { lang: "objective-c", name: "yykit-macro", url: `${yykit}/YYKit/Base/YYKitMacro.h` },
  // Objective-C++ has a hand lexer.
  // Its grammar repeats Objective-C's, so it reads Objective-C's coverage input too.
  { lang: "objective-cpp", name: "coverage", text: objectiveCppCoverage },
  {
    lang: "objective-cpp",
    name: "grammar-misc-002",
    url: `${betterObjcpp}/language_examples/misc_002.mm`,
  },
  {
    lang: "objective-cpp",
    name: "grammar-misc-003",
    url: `${betterObjcpp}/language_examples/misc_003.mm`,
  },
  { lang: "objective-cpp", name: "objective-c-coverage", text: objectiveCCoverage },
  {
    lang: "objective-cpp",
    name: "react-native-component-view-registry",
    url: `${reactNative}/packages/react-native/React/Fabric/Mounting/RCTComponentViewRegistry.mm`,
  },
  {
    lang: "objective-cpp",
    name: "react-native-dev-loading-view",
    url: `${reactNative}/packages/react-native/React/CoreModules/RCTDevLoadingView.mm`,
  },
  {
    lang: "objective-cpp",
    name: "react-native-device-info",
    url: `${reactNative}/packages/react-native/React/CoreModules/RCTDeviceInfo.mm`,
  },
  {
    lang: "objective-cpp",
    name: "react-native-legacy-interop-coordinator",
    url: `${reactNative}/packages/react-native/ReactCommon/react/renderer/components/legacyviewmanagerinterop/platform/ios/react/renderer/components/legacyviewmanagerinterop/RCTLegacyViewManagerInteropCoordinator.mm`,
  },
  {
    lang: "objective-cpp",
    name: "react-native-mounting-manager",
    url: `${reactNative}/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm`,
  },
  {
    lang: "objective-cpp",
    name: "react-native-surface-presenter",
    url: `${reactNative}/packages/react-native/React/Fabric/RCTSurfacePresenter.mm`,
  },
  {
    lang: "objective-cpp",
    name: "react-native-virtual-view",
    url: `${reactNative}/packages/react-native/React/Fabric/Mounting/ComponentViews/VirtualView/RCTVirtualViewComponentView.mm`,
  },
  { lang: "objective-cpp", name: "sample", url: `${samples}/objective-cpp.sample` },
  { lang: "pascal", name: "coverage", text: pascalCoverage },
  { lang: "pascal", name: "horse-commons", url: `${horse}/src/Horse.Commons.pas` },
  { lang: "pascal", name: "horse-http2-framing", url: `${horse}/src/Horse.Core.Http2.Framing.pas` },
  {
    lang: "pascal",
    name: "horse-websocket-console",
    url: `${horse}/samples/lazarus/console_websocket/console_websocket.lpr`,
  },
  { lang: "pascal", name: "r8brain-dll", url: `${r8brain}/DLL/r8bsrc.pas` },
  { lang: "pascal", name: "sample", url: `${samples}/pascal.sample` },
  // Perl runs on the TextMate engine. Its heredocs hand HTML, XML, CSS,
  // JavaScript and SQL to their lexers.
  { lang: "perl", name: "coverage", text: perlCoverage },
  { lang: "perl", name: "embedded", text: perlEmbedded },
  { lang: "perl", name: "sample", url: `${samples}/perl.sample` },
  { lang: "perl", name: "sqitch-engine-pg", url: `${sqitch}/lib/App/Sqitch/Engine/pg.pm` },
  { lang: "perl", name: "sqitch-engine-sqlite", url: `${sqitch}/lib/App/Sqitch/Engine/sqlite.pm` },
  // PHP runs on the TextMate engine. Its strings and heredocs hand SQL, HTML,
  // XML, JavaScript, JSON and CSS to their lexers.
  { lang: "php", name: "coverage", text: phpCoverage },
  { lang: "php", name: "embedded", text: phpEmbedded },
  {
    lang: "php",
    name: "laravel-postgres-grammar",
    url: `${laravel}/src/Illuminate/Database/Query/Grammars/PostgresGrammar.php`,
  },
  { lang: "php", name: "laravel-router", url: `${laravel}/src/Illuminate/Routing/Router.php` },
  { lang: "php", name: "sample", url: `${samples}/php.sample` },
  // PostCSS has a lexer of its own on the rule engine.
  { lang: "postcss", name: "coverage", text: postcssCoverage },
  {
    lang: "postcss",
    name: "custom-media-basic",
    url: `${csstools}/plugins/postcss-custom-media/test/basic.css`,
  },
  {
    lang: "postcss",
    name: "custom-selectors-basic",
    url: `${csstools}/plugins/postcss-custom-selectors/test/basic.css`,
  },
  {
    lang: "postcss",
    name: "mixins-arguments",
    url: `${csstools}/plugins/postcss-mixins/test/arguments.css`,
  },
  {
    lang: "postcss",
    name: "mixins-spaces",
    url: `${csstools}/plugins/postcss-mixins/test/spaces.css`,
  },
  {
    lang: "postcss",
    name: "nesting-at-nest",
    url: `${csstools}/plugins/postcss-nesting/test/at-nest.css`,
  },
  {
    lang: "postcss",
    name: "nesting-spec-examples",
    url: `${csstools}/plugins/postcss-nesting/test/spec-examples.css`,
  },
  { lang: "postcss", name: "sample", url: `${samples}/postcss.sample` },
  {
    lang: "postcss",
    name: "tailwind-preflight",
    url: `${tailwind}/packages/tailwindcss/preflight.css`,
  },
  { lang: "powershell", name: "coverage", text: powershellCoverage },
  { lang: "powershell", name: "dotnet-install", url: `${dotnetInstall}/src/dotnet-install.ps1` },
  {
    lang: "powershell",
    name: "install-powershell",
    url: `${powershell}/tools/install-powershell.ps1`,
  },
  { lang: "powershell", name: "sample", url: `${samples}/powershell.sample` },
  {
    lang: "powershell",
    name: "set-release-tag",
    url: `${powershell}/tools/releaseBuild/setReleaseTag.ps1`,
  },
  // Protobuf runs on the TextMate engine. Shiki's Markdown grammar has no
  // Protobuf fence, so no Markdown input embeds it.
  { lang: "proto", name: "coverage", text: protoCoverage },
  { lang: "proto", name: "googleapis-http", url: `${googleapis}/google/api/http.proto` },
  {
    lang: "proto",
    name: "googleapis-operations",
    url: `${googleapis}/google/longrunning/operations.proto`,
  },
  { lang: "proto", name: "grpc-route-guide", url: `${grpc}/examples/protos/route_guide.proto` },
  { lang: "proto", name: "sample", url: `${samples}/proto.sample` },
  {
    lang: "python",
    name: "black-attribute-access-on-number-literals",
    url: `${black}/tests/data/cases/attribute_access_on_number_literals.py`,
  },
  {
    lang: "python",
    name: "black-bytes-docstring",
    url: `${black}/tests/data/cases/bytes_docstring.py`,
  },
  { lang: "python", name: "black-fmtonoff", url: `${black}/tests/data/cases/fmtonoff.py` },
  { lang: "python", name: "black-pep-701", url: `${black}/tests/data/cases/pep_701.py` },
  {
    lang: "python",
    name: "black-python2-detection",
    url: `${black}/tests/data/miscellaneous/python2_detection.py`,
  },
  {
    lang: "python",
    name: "black-string-prefixes",
    url: `${black}/tests/data/cases/string_prefixes.py`,
  },
  {
    lang: "python",
    name: "black-string-quotes",
    url: `${black}/tests/data/miscellaneous/string_quotes.py`,
  },
  { lang: "python", name: "black-strings", url: `${black}/src/black/strings.py` },
  { lang: "python", name: "coverage", text: pythonCoverage },
  { lang: "python", name: "fastapi-routing", url: `${fastapi}/fastapi/routing.py` },
  { lang: "python", name: "flask-helpers", url: `${flask}/src/flask/helpers.py` },
  { lang: "python", name: "pytest-python", url: `${pytest}/src/_pytest/python.py` },
  { lang: "python", name: "requests-models", url: `${requests}/src/requests/models.py` },
  { lang: "python", name: "rich-console", url: `${rich}/rich/console.py` },
  {
    lang: "python",
    name: "ruff-class",
    url: `${ruff}/crates/ruff_python_parser/resources/valid/statement/class.py`,
  },
  { lang: "python", name: "sample", url: `${samples}/python.sample` },
  { lang: "r", name: "coverage", text: rCoverage },
  { lang: "r", name: "dplyr-across", url: `${dplyr}/R/across.R` },
  { lang: "r", name: "dplyr-case-when", url: `${dplyr}/R/case-when.R` },
  { lang: "r", name: "dplyr-filter", url: `${dplyr}/R/filter.R` },
  { lang: "r", name: "dplyr-mutate", url: `${dplyr}/R/mutate.R` },
  { lang: "r", name: "ggplot2-geom-point", url: `${ggplot2}/R/geom-point.R` },
  { lang: "r", name: "sample", url: `${samples}/r.sample` },
  { lang: "ruby", name: "coverage", text: rubyCoverage },
  { lang: "ruby", name: "cpp-lua-heredocs", text: rubyCppLuaHeredocs },
  { lang: "ruby", name: "devise", url: `${devise}/lib/devise.rb` },
  { lang: "ruby", name: "end-html", text: rubyEndHtml },
  { lang: "ruby", name: "heredocs", text: rubyHeredocs },
  { lang: "ruby", name: "html-heredocs", text: rubyHtmlHeredocs },
  { lang: "ruby", name: "jekyll-site", url: `${jekyll}/lib/jekyll/site.rb` },
  { lang: "ruby", name: "js-heredocs", text: rubyJsHeredocs },
  { lang: "ruby", name: "puma-server", url: `${puma}/lib/puma/server.rb` },
  { lang: "ruby", name: "rack-request", url: `${rack}/lib/rack/request.rb` },
  { lang: "ruby", name: "rack-response", url: `${rack}/lib/rack/response.rb` },
  { lang: "ruby", name: "rack-spec-headers", url: `${rack}/test/spec_headers.rb` },
  { lang: "ruby", name: "rack-spec-lint", url: `${rack}/test/spec_lint.rb` },
  {
    lang: "ruby",
    name: "rails-callbacks",
    url: `${rails}/activesupport/lib/active_support/callbacks.rb`,
  },
  {
    lang: "ruby",
    name: "rails-inflector",
    url: `${rails}/activesupport/lib/active_support/inflector/methods.rb`,
  },
  { lang: "ruby", name: "rake-reduce-compat-test", url: `${rake}/test/test_rake_reduce_compat.rb` },
  { lang: "ruby", name: "rake-task", url: `${rake}/lib/rake/task.rb` },
  { lang: "ruby", name: "rspec-example", url: `${rspecCore}/lib/rspec/core/example.rb` },
  { lang: "ruby", name: "rubocop-cop-base", url: `${rubocop}/lib/rubocop/cop/base.rb` },
  {
    lang: "ruby",
    name: "rubocop-duplicated-gem",
    url: `${rubocop}/lib/rubocop/cop/bundler/duplicated_gem.rb`,
  },
  {
    lang: "ruby",
    name: "rubocop-line-length-spec",
    url: `${rubocop}/spec/rubocop/cop/layout/line_length_spec.rb`,
  },
  {
    lang: "ruby",
    name: "rubocop-percent-literal-delimiters-spec",
    url: `${rubocop}/spec/rubocop/cop/style/percent_literal_delimiters_spec.rb`,
  },
  {
    lang: "ruby",
    name: "rubocop-quoted-symbols-spec",
    url: `${rubocop}/spec/rubocop/cop/style/quoted_symbols_spec.rb`,
  },
  {
    lang: "ruby",
    name: "rubocop-redundant-percent-q-spec",
    url: `${rubocop}/spec/rubocop/cop/style/redundant_percent_q_spec.rb`,
  },
  {
    lang: "ruby",
    name: "rubocop-regexp-literal-spec",
    url: `${rubocop}/spec/rubocop/cop/style/regexp_literal_spec.rb`,
  },
  {
    lang: "ruby",
    name: "rubocop-symbol-array-spec",
    url: `${rubocop}/spec/rubocop/cop/style/symbol_array_spec.rb`,
  },
  {
    lang: "ruby",
    name: "rubocop-useless-assignment-spec",
    url: `${rubocop}/spec/rubocop/cop/lint/useless_assignment_spec.rb`,
  },
  { lang: "ruby", name: "sample", url: `${samples}/ruby.sample` },
  { lang: "ruby", name: "thor", url: `${thor}/lib/thor.rb` },
  { lang: "ruby", name: "xml-heredocs", text: rubyXmlHeredocs },
  { lang: "ruby", name: "yaml-heredocs", text: rubyYamlHeredocs },
  { lang: "rust", name: "core-macros", url: `${rustc}/library/core/src/macros/mod.rs` },
  { lang: "rust", name: "coverage", text: rustCoverage },
  {
    lang: "rust",
    name: "ripgrep-searcher",
    url: `${ripgrep}/crates/searcher/src/searcher/mod.rs`,
  },
  { lang: "rust", name: "sample", url: `${samples}/rust.sample` },
  { lang: "rust", name: "serde-de", url: `${serde}/serde_core/src/de/mod.rs` },
  // Shiki's Markdown grammar has no Sass fence, so no Markdown input embeds Sass.
  { lang: "sass", name: "bulma-functions", url: `${bulmaSass}/sass/utilities/functions.sass` },
  { lang: "sass", name: "bulma-generic", url: `${bulmaSass}/sass/base/generic.sass` },
  { lang: "sass", name: "bulma-mixins", url: `${bulmaSass}/sass/utilities/mixins.sass` },
  { lang: "sass", name: "bulma-navbar", url: `${bulmaSass}/sass/components/navbar.sass` },
  { lang: "sass", name: "coverage", text: sassCoverage },
  { lang: "sass", name: "sample", url: `${samples}/sass.sample` },
  { lang: "scala", name: "circe-build", url: `${circe}/build.sbt` },
  {
    lang: "scala",
    name: "circe-json",
    url: `${circe}/modules/core/shared/src/main/scala/io/circe/Json.scala`,
  },
  { lang: "scala", name: "coverage", text: scalaCoverage },
  { lang: "scala", name: "sample", url: `${samples}/scala.sample` },
  {
    lang: "scala",
    name: "scala3-boundary",
    url: `${scala3}/library/src/scala/util/boundary.scala`,
  },
  {
    lang: "scala",
    name: "scala3-source-position",
    url: `${scala3}/compiler/src/dotty/tools/dotc/util/SourcePosition.scala`,
  },
  { lang: "scss", name: "angular-menu", url: `${angularComponents}/src/material/menu/menu.scss` },
  { lang: "scss", name: "bootstrap-button", url: `${bootstrap}/scss/buttons/_button.scss` },
  { lang: "scss", name: "bootstrap-functions", url: `${bootstrap}/scss/_functions.scss` },
  {
    lang: "scss",
    name: "bootstrap-mixins-form-validation",
    url: `${bootstrap}/scss/mixins/_form-validation.scss`,
  },
  { lang: "scss", name: "bootstrap-mixins-grid", url: `${bootstrap}/scss/mixins/_grid.scss` },
  { lang: "scss", name: "bootstrap-navbar", url: `${bootstrap}/scss/_navbar.scss` },
  { lang: "scss", name: "bootstrap-root", url: `${bootstrap}/scss/_root.scss` },
  { lang: "scss", name: "bootstrap-utilities", url: `${bootstrap}/scss/_utilities.scss` },
  { lang: "scss", name: "bulma-button", url: `${bulma}/sass/elements/button.scss` },
  { lang: "scss", name: "bulma-functions", url: `${bulma}/sass/utilities/functions.scss` },
  { lang: "scss", name: "bulma-mixins", url: `${bulma}/sass/utilities/mixins.scss` },
  { lang: "scss", name: "coverage", text: scssCoverage },
  { lang: "scss", name: "sample", url: `${samples}/scss.sample` },
  { lang: "shaderlab", name: "coverage", text: shaderlabCoverage },
  {
    lang: "shaderlab",
    name: "kinobloom-bloom",
    url: `${kinoBloom}/Assets/Kino/Bloom/Shader/Bloom.shader`,
  },
  {
    lang: "shaderlab",
    name: "kinobloom-cubemap",
    url: `${kinoBloom}/Assets/SkyboxPlus/Cubemap.shader`,
  },
  {
    lang: "shaderlab",
    name: "kinobloom-gradients",
    url: `${kinoBloom}/Assets/SkyboxPlus/Gradients.shader`,
  },
  { lang: "shaderlab", name: "sample", url: `${samples}/shaderlab.sample` },
  {
    lang: "shaderlab",
    name: "unity-mobile-vertexlit",
    url: `${unityBuiltinShaders}/DefaultResourcesExtra/Mobile/Mobile-VertexLit.shader`,
  },
  {
    lang: "shaderlab",
    name: "unity-particle-add",
    url: `${unityBuiltinShaders}/DefaultResourcesExtra/Particle%20Add.shader`,
  },
  {
    lang: "shaderlab",
    name: "unity-skybox",
    url: `${unityBuiltinShaders}/DefaultResourcesExtra/Skybox.shader`,
  },
  {
    lang: "shaderlab",
    name: "unity-sprites-diffuse",
    url: `${unityBuiltinShaders}/DefaultResourcesExtra/Sprites-Diffuse.shader`,
  },
  {
    lang: "shaderlab",
    name: "unity-ui-default",
    url: `${unityBuiltinShaders}/DefaultResourcesExtra/UI/UI-Default.shader`,
  },
  {
    lang: "shaderlab",
    name: "unity-unlit-alpha",
    url: `${unityBuiltinShaders}/DefaultResourcesExtra/Unlit/Unlit-Alpha.shader`,
  },
  { lang: "shellscript", name: "bats-core-bats", url: `${batsCore}/libexec/bats-core/bats` },
  {
    lang: "shellscript",
    name: "bats-core-gather-tests",
    url: `${batsCore}/libexec/bats-core/bats-gather-tests`,
  },
  { lang: "shellscript", name: "coverage", text: shellscriptCoverage },
  { lang: "shellscript", name: "docker-install", url: `${dockerInstall}/install.sh` },
  { lang: "shellscript", name: "homebrew-uninstall", url: `${homebrewInstall}/uninstall.sh` },
  { lang: "shellscript", name: "nvm", url: `${nvm}/nvm.sh` },
  {
    lang: "shellscript",
    name: "ohmyzsh-alias-finder-test",
    url: `${ohmyzsh}/plugins/alias-finder/tests/test_run.sh`,
  },
  { lang: "shellscript", name: "pyenv-init", url: `${pyenv}/libexec/pyenv-init` },
  { lang: "shellscript", name: "ruby-build", url: `${rubyBuild}/bin/ruby-build` },
  { lang: "shellscript", name: "sample", url: `${samples}/shellscript.sample` },
  { lang: "shellscript", name: "unicode-words", text: shellscriptUnicodeWords },
  { lang: "sql", name: "coverage", text: sqlCoverage },
  {
    lang: "sql",
    name: "northwind-pubs",
    url: `${sqlServerSamples}/samples/databases/northwind-pubs/instpubs.sql`,
  },
  {
    lang: "sql",
    name: "postgres-create-table",
    url: `${postgres}/src/test/regress/sql/create_table.sql`,
  },
  { lang: "sql", name: "postgres-select", url: `${postgres}/src/test/regress/sql/select.sql` },
  { lang: "sql", name: "postgres-with", url: `${postgres}/src/test/regress/sql/with.sql` },
  { lang: "sql", name: "sample", url: `${samples}/sql.sample` },
  {
    lang: "sql",
    name: "ssms-create-table",
    url: `${sqlServerSamples}/samples/features/ssms-templates/Sql/Table/Create%20Table.sql`,
  },
  { lang: "ssh-config", name: "coverage", text: sshConfigCoverage },
  { lang: "svelte", name: "capture-ends", text: svelteCaptureEnds },
  { lang: "svelte", name: "coffee-dollar", text: svelteCoffeeDollar },
  { lang: "svelte", name: "coverage", text: svelteCoverage },
  { lang: "svelte", name: "dollar-script", text: svelteDollarScript },
  { lang: "svelte", name: "invalid-tags", text: svelteInvalidTags },
  {
    lang: "svelte",
    name: "kit-root",
    url: `${svelteKit}/packages/kit/src/runtime/components/root.svelte`,
  },
  { lang: "svelte", name: "less-pop", text: svelteLessPop },
  { lang: "svelte", name: "sample", url: `${samples}/svelte.sample` },
  { lang: "svelte", name: "script-close", text: svelteScriptClose },
  {
    lang: "svelte",
    name: "site-kit-docs-contents",
    url: `${svelteSiteKit}/src/lib/docs/DocsContents.svelte`,
  },
  {
    lang: "svelte",
    name: "site-kit-mobile-menu",
    url: `${svelteSiteKit}/src/lib/nav/MobileMenu.svelte`,
  },
  { lang: "svelte", name: "site-kit-nav", url: `${svelteSiteKit}/src/lib/nav/Nav.svelte` },
  {
    lang: "svelte",
    name: "site-kit-search-box",
    url: `${svelteSiteKit}/src/lib/search/SearchBox.svelte`,
  },
  {
    lang: "svelte",
    name: "site-kit-search-result-list",
    url: `${svelteSiteKit}/src/lib/search/SearchResultList.svelte`,
  },
  { lang: "svelte", name: "site-kit-text", url: `${svelteSiteKit}/src/lib/components/Text.svelte` },
  { lang: "svelte", name: "site-kit-tooltip", url: `${svelteSiteKit}/src/lib/docs/Tooltip.svelte` },
  {
    lang: "svelte",
    name: "tests-const-tag-component",
    url: `${svelte}/packages/svelte/tests/runtime-legacy/samples/const-tag-component/main.svelte`,
  },
  {
    lang: "svelte",
    name: "tests-destructure-async-assignments",
    url: `${svelte}/packages/svelte/tests/runtime-runes/samples/destructure-async-assignments/main.svelte`,
  },
  {
    lang: "svelte",
    name: "tests-form-default-value",
    url: `${svelte}/packages/svelte/tests/runtime-runes/samples/form-default-value/main.svelte`,
  },
  {
    lang: "svelte",
    name: "tests-props-default-value-behavior",
    url: `${svelte}/packages/svelte/tests/runtime-runes/samples/props-default-value-behavior/main.svelte`,
  },
  {
    lang: "svelte",
    name: "tests-style-directive-mutations",
    url: `${svelte}/packages/svelte/tests/runtime-runes/samples/style-directive-mutations/main.svelte`,
  },
  {
    lang: "swift",
    name: "alamofire-af-error",
    url: `${alamofire}/Source/Core/AFError.swift`,
  },
  {
    lang: "swift",
    name: "algorithms-chunked",
    url: `${swiftAlgorithms}/Sources/Algorithms/Chunked.swift`,
  },
  {
    lang: "swift",
    name: "argument-parser-argument",
    url: `${argumentParser}/Sources/ArgumentParser/Parsable%20Properties/Argument.swift`,
  },
  {
    lang: "swift",
    name: "argument-parser-command-parser",
    url: `${argumentParser}/Sources/ArgumentParser/Parsing/CommandParser.swift`,
  },
  {
    lang: "swift",
    name: "composable-store",
    url: `${composable}/Sources/ComposableArchitecture/Store.swift`,
  },
  { lang: "swift", name: "coverage", text: swiftCoverage },
  {
    lang: "swift",
    name: "kingfisher-image-processor",
    url: `${kingfisher}/Sources/Image/ImageProcessor.swift`,
  },
  {
    lang: "swift",
    name: "nio-codec",
    url: `${nio}/Sources/NIOCore/Codec.swift`,
  },
  { lang: "swift", name: "sample", url: `${samples}/swift.sample` },
  {
    lang: "swift",
    name: "snapshot-assert-snapshot",
    url: `${snapshotTesting}/Sources/SnapshotTesting/AssertSnapshot.swift`,
  },
  {
    lang: "swift",
    name: "string-processing-algorithms-tests",
    url: `${stringProcessing}/Tests/RegexTests/AlgorithmsTests.swift`,
  },
  {
    lang: "swift",
    name: "string-processing-custom-tests",
    url: `${stringProcessing}/Tests/RegexBuilderTests/CustomTests.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-decl-func-keyword-argument-labels",
    url: `${swiftTests}/test/decl/func/keyword-argument-labels.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-decl-func-rethrows",
    url: `${swiftTests}/test/decl/func/rethrows.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-decl-import-import",
    url: `${swiftTests}/test/decl/import/import.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-decl-protocol-protocol-enum-witness",
    url: `${swiftTests}/test/decl/protocol/protocol_enum_witness.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-decl-protocol-protocols",
    url: `${swiftTests}/test/decl/protocol/protocols.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-expr-expressions",
    url: `${swiftTests}/test/expr/expressions.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-expr-primary-selector-selector",
    url: `${swiftTests}/test/expr/primary/selector/selector.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-expr-unary-async-await",
    url: `${swiftTests}/test/expr/unary/async_await.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-parse-conditionalcompilation-basicparseerrors",
    url: `${swiftTests}/test/Parse/ConditionalCompilation/basicParseErrors.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-parse-escaped-identifiers",
    url: `${swiftTests}/test/Parse/escaped_identifiers.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-parse-operator-decl",
    url: `${swiftTests}/test/Parse/operator_decl.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-parse-raw-string",
    url: `${swiftTests}/test/Parse/raw_string.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-parse-raw-string-errors",
    url: `${swiftTests}/test/Parse/raw_string_errors.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-parse-trailing-comma",
    url: `${swiftTests}/test/Parse/trailing-comma.swift`,
  },
  {
    lang: "swift",
    name: "swift-test-parse-type-expr",
    url: `${swiftTests}/test/Parse/type_expr.swift`,
  },
  {
    lang: "swift",
    name: "testing-runner-tests",
    url: `${swiftTesting}/Tests/TestingTests/RunnerTests.swift`,
  },
  // Shiki's Markdown grammar has no fence of its own for TeX: its `tex` fence embeds LaTeX.
  { lang: "systemd", name: "coverage", text: systemdCoverage },
  { lang: "tex", name: "coverage", text: texCoverage },
  {
    lang: "tex",
    name: "latex-basics-iffalse",
    url: `${latexBasics}/test/colorize-fixtures/iffalse.tex`,
  },
  {
    lang: "tex",
    name: "latex-basics-math-envs",
    url: `${latexBasics}/test/colorize-fixtures/math-envs.tex`,
  },
  {
    lang: "tex",
    name: "latex-basics-maths-inline",
    url: `${latexBasics}/test/colorize-fixtures/maths-inline.tex`,
  },
  {
    lang: "tex",
    name: "latex-basics-skeleton",
    url: `${latexBasics}/test/colorize-fixtures/skeleton.dtx`,
  },
  {
    lang: "tex",
    name: "latex-basics-subeqn",
    url: `${latexBasics}/test/colorize-fixtures/subeqn.dtx`,
  },
  { lang: "tex", name: "sample", url: `${samples}/tex.sample` },
  { lang: "toml", name: "burntsushi-example", url: `${burntsushiToml}/_example/example.toml` },
  { lang: "toml", name: "cargo-manifest", url: `${cargo}/Cargo.toml` },
  { lang: "toml", name: "clap-manifest", url: `${clap}/Cargo.toml` },
  { lang: "toml", name: "coverage", text: tomlCoverage },
  { lang: "toml", name: "poetry-pyproject", url: `${poetry}/pyproject.toml` },
  { lang: "toml", name: "ripgrep-manifest", url: `${ripgrep}/Cargo.toml` },
  { lang: "toml", name: "ruff-pyproject", url: `${ruff}/pyproject.toml` },
  { lang: "toml", name: "sample", url: `${samples}/toml.sample` },
  { lang: "toml", name: "tokio-manifest", url: `${tokio}/tokio/Cargo.toml` },
  {
    lang: "toml",
    name: "toml-test-inline-table-key-dotted-01",
    url: `${tomlTest}/tests/valid/inline-table/key-dotted-01.toml`,
  },
  {
    lang: "toml",
    name: "toml-test-key-quoted-unicode",
    url: `${tomlTest}/tests/valid/key/quoted-unicode.toml`,
  },
  { lang: "tsv", name: "coverage", text: tsvCoverage },
  { lang: "tsx", name: "coverage", text: typescriptCoverage },
  { lang: "tsx", name: "sample", url: `${samples}/tsx.sample` },
  { lang: "tsx", name: "shadcn-chart", url: `${shadcn}/apps/v4/registry/new-york-v4/ui/chart.tsx` },
  {
    lang: "tsx",
    name: "shadcn-combobox",
    url: `${shadcn}/apps/v4/registry/new-york-v4/ui/combobox.tsx`,
  },
  {
    lang: "tsx",
    name: "shadcn-sidebar",
    url: `${shadcn}/apps/v4/registry/new-york-v4/ui/sidebar.tsx`,
  },
  {
    lang: "tsx",
    name: "tsc-async-with-var-shadowing-es6",
    url: `${typescriptTests}/conformance/async/es6/asyncWithVarShadowing_es6.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-await-using-declarations-11",
    url: `${typescriptTests}/conformance/statements/VariableStatements/usingDeclarations/awaitUsingDeclarations.11.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-co-and-contra-variant-inferences3",
    url: `${typescriptTests}/compiler/coAndContraVariantInferences3.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-conflicting-declarations-import-from-namespace2",
    url: `${typescriptTests}/compiler/conflictingDeclarationsImportFromNamespace2.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-contextual-type-caching",
    url: `${typescriptTests}/compiler/contextualTypeCaching.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-contravariant-only-inference-from-annotated-function-js",
    url: `${typescriptTests}/compiler/contravariantOnlyInferenceFromAnnotatedFunctionJs.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-declaration-emit-higher-order-retained-generics",
    url: `${typescriptTests}/compiler/declarationEmitHigherOrderRetainedGenerics.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-dependent-destructured-variables-from-nested-patterns",
    url: `${typescriptTests}/conformance/controlFlow/dependentDestructuredVariablesFromNestedPatterns.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-divergent-accessors-types7",
    url: `${typescriptTests}/compiler/divergentAccessorsTypes7.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-fix-signature-caching",
    url: `${typescriptTests}/conformance/fixSignatureCaching.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-jsdoc-disallowed-in-typescript",
    url: `${typescriptTests}/conformance/jsdoc/jsdocDisallowedInTypescript.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-jsx-namespace-prefix-in-name",
    url: `${typescriptTests}/compiler/jsxNamespacePrefixInName.tsx`,
  },
  {
    lang: "tsx",
    name: "tsc-parserharness",
    url: `${typescriptTests}/conformance/parser/ecmascript5/RealWorld/parserharness.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-plain-jsgrammar-errors",
    url: `${typescriptTests}/conformance/salsa/plainJSGrammarErrors.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-source-map-validation-statements",
    url: `${typescriptTests}/compiler/sourceMapValidationStatements.ts`,
  },
  {
    lang: "tsx",
    name: "tsc-tsx-react-emit-entities",
    url: `${typescriptTests}/conformance/jsx/tsxReactEmitEntities.tsx`,
  },
  {
    lang: "tsx",
    name: "tsc-yield-expression-inner-comment-emit",
    url: `${typescriptTests}/compiler/yieldExpressionInnerCommentEmit.ts`,
  },
  { lang: "typescript", name: "coverage", text: typescriptCoverage },
  { lang: "typescript", name: "ky-core", url: `${ky}/source/core/Ky.ts` },
  { lang: "typescript", name: "sample", url: `${samples}/typescript.sample` },
  {
    lang: "typescript",
    name: "tsc-assertion-type-predicates1",
    url: `${typescriptTests}/conformance/controlFlow/assertionTypePredicates1.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-async-with-var-shadowing-es6",
    url: `${typescriptTests}/conformance/async/es6/asyncWithVarShadowing_es6.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-await-using-declarations-11",
    url: `${typescriptTests}/conformance/statements/VariableStatements/usingDeclarations/awaitUsingDeclarations.11.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-check-merged-global-umdsymbol",
    url: `${typescriptTests}/compiler/checkMergedGlobalUMDSymbol.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-const-assertions",
    url: `${typescriptTests}/conformance/expressions/typeAssertions/constAssertions.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-constructor-with-incomplete-type-annotation",
    url: `${typescriptTests}/compiler/constructorWithIncompleteTypeAnnotation.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-contravariant-only-inference-from-annotated-function-js",
    url: `${typescriptTests}/compiler/contravariantOnlyInferenceFromAnnotatedFunctionJs.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-declaration-emit-higher-order-retained-generics",
    url: `${typescriptTests}/compiler/declarationEmitHigherOrderRetainedGenerics.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-declaration-emit-mapped-type-preserves-type-parameter-constraint",
    url: `${typescriptTests}/compiler/declarationEmitMappedTypePreservesTypeParameterConstraint.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-duplicate-identifier-binding-element-in-parameter-declaration1",
    url: `${typescriptTests}/compiler/duplicateIdentifierBindingElementInParameterDeclaration1.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-erasable-syntax-only",
    url: `${typescriptTests}/compiler/erasableSyntaxOnly.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-fix-signature-caching",
    url: `${typescriptTests}/conformance/fixSignatureCaching.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-intra-expression-inferences",
    url: `${typescriptTests}/conformance/types/typeRelationships/typeInference/intraExpressionInferences.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-jsdoc-disallowed-in-typescript",
    url: `${typescriptTests}/conformance/jsdoc/jsdocDisallowedInTypescript.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-source-map-validation-statements",
    url: `${typescriptTests}/compiler/sourceMapValidationStatements.ts`,
  },
  {
    lang: "typescript",
    name: "tsc-yield-expression-inner-comment-emit",
    url: `${typescriptTests}/compiler/yieldExpressionInnerCommentEmit.ts`,
  },
  {
    lang: "typescript",
    name: "vue-api-create-app",
    url: `${vue}/packages/runtime-core/src/apiCreateApp.ts`,
  },
  {
    lang: "typescript",
    name: "vue-effect",
    url: `${vue}/packages/reactivity/src/effect.ts`,
  },
  {
    lang: "typescript",
    name: "zod-classic-schemas",
    url: `${zod}/packages/zod/src/v4/classic/schemas.ts`,
  },
  { lang: "vb", name: "coverage", text: vbCoverage },
  {
    lang: "vb",
    name: "roslyn-error-method-symbol",
    url: `${roslyn}/src/Compilers/VisualBasic/Portable/Symbols/ErrorMethodSymbol.vb`,
  },
  {
    lang: "vb",
    name: "roslyn-named-type-binder",
    url: `${roslyn}/src/Compilers/VisualBasic/Portable/Binding/NamedTypeBinder.vb`,
  },
  {
    lang: "vb",
    name: "roslyn-special-members",
    url: `${roslyn}/src/Compilers/VisualBasic/Portable/Symbols/SpecialMembers.vb`,
  },
  {
    lang: "vb",
    name: "roslyn-typed-constant",
    url: `${roslyn}/src/Compilers/VisualBasic/Portable/Symbols/TypedConstant.vb`,
  },
  {
    lang: "vb",
    name: "roslyn-with-block-binder",
    url: `${roslyn}/src/Compilers/VisualBasic/Portable/Binding/Binder_WithBlock.vb`,
  },
  { lang: "vb", name: "sample", url: `${samples}/vb.sample` },
  { lang: "vue", name: "coverage", text: vueCoverage },
  { lang: "vue", name: "coverage-blocks", text: vueCoverageBlocks },
  { lang: "vue", name: "less-pop", text: vueLessPop },
  { lang: "vue", name: "md-one-line", text: vueMdOneLine },
  { lang: "vue", name: "nested-components", text: vueNestedComponents },
  {
    lang: "vue",
    name: "playground-app",
    url: `${vue}/packages-private/sfc-playground/src/App.vue`,
  },
  {
    lang: "vue",
    name: "playground-header",
    url: `${vue}/packages-private/sfc-playground/src/Header.vue`,
  },
  {
    lang: "vue",
    name: "playground-sun",
    url: `${vue}/packages-private/sfc-playground/src/icons/Sun.vue`,
  },
  {
    lang: "vue",
    name: "playground-version-select",
    url: `${vue}/packages-private/sfc-playground/src/VersionSelect.vue`,
  },
  { lang: "vue", name: "sample", url: `${samples}/vue.sample` },
  { lang: "vue", name: "script-close", text: vueScriptClose },
  { lang: "vue", name: "ts-end-tag", text: vueTsEndTag },
  {
    lang: "vue",
    name: "vitepress-badge",
    url: `${vitepress}/src/client/theme-default/components/VPBadge.vue`,
  },
  {
    lang: "vue",
    name: "vitepress-carbon-ads",
    url: `${vitepress}/src/client/theme-default/components/VPCarbonAds.vue`,
  },
  {
    lang: "vue",
    name: "vitepress-image",
    url: `${vitepress}/src/client/theme-default/components/VPImage.vue`,
  },
  {
    lang: "vue",
    name: "vitepress-layout",
    url: `${vitepress}/src/client/theme-default/Layout.vue`,
  },
  {
    lang: "vue",
    name: "vitepress-local-search-box",
    url: `${vitepress}/src/client/theme-default/components/VPLocalSearchBox.vue`,
  },
  { lang: "vue", name: "vitepress-modal-demo", url: `${vitepress}/docs/components/ModalDemo.vue` },
  {
    lang: "vue",
    name: "vitepress-nav-bar-hamburger",
    url: `${vitepress}/src/client/theme-default/components/VPNavBarHamburger.vue`,
  },
  {
    lang: "vue",
    name: "vitepress-nav-menu-group",
    url: `${vitepress}/src/client/theme-default/components/VPNavMenuGroup.vue`,
  },
  {
    lang: "vue",
    name: "vitepress-not-found",
    url: `${vitepress}/src/client/theme-default/NotFound.vue`,
  },
  {
    lang: "vue",
    name: "vitepress-switch",
    url: `${vitepress}/src/client/theme-default/components/VPSwitch.vue`,
  },
  { lang: "xml", name: "ant-build", url: `${ant}/build.xml` },
  {
    lang: "xml",
    name: "ant-checkstyle-frames",
    url: `${ant}/src/etc/checkstyle/checkstyle-frames.xsl`,
  },
  { lang: "xml", name: "ant-junit-frames", url: `${ant}/src/etc/junit-frames.xsl` },
  { lang: "xml", name: "ant-junit-noframes", url: `${ant}/src/etc/junit-noframes.xsl` },
  {
    lang: "xml",
    name: "bootstrap-logo",
    url: `${bootstrap}/site/static/docs/%5Bversion%5D/assets/brand/bootstrap-logo.svg`,
  },
  { lang: "xml", name: "commons-lang-pom", url: `${commonsLang}/pom.xml` },
  { lang: "xml", name: "coverage", text: xmlCoverage },
  { lang: "xml", name: "coverage-jsp-comment", text: xmlCoverageJspComment },
  {
    lang: "xml",
    name: "foundation-keyed-archive",
    url: `${foundation}/Tests/Foundation/Resources/NSKeyedUnarchiver-ConcreteValueTest.plist`,
  },
  { lang: "xml", name: "rome-at", url: `${rome}/rome-modules/src/test/resources/xml/at.xml` },
  {
    lang: "xml",
    name: "rome-slashdot",
    url: `${rome}/rome-modules/src/test/resources/xml/slashdot.xml`,
  },
  {
    lang: "xml",
    name: "rome-yahoo-top-songs",
    url: `${rome}/rome-modules/src/test/resources/data/YahooTopSongs.xml`,
  },
  { lang: "xml", name: "sample", url: `${samples}/xml.sample` },
  {
    lang: "xml",
    name: "views-activity-entrance",
    url: `${viewsWidgets}/ConstraintLayoutExamples/motionlayoutintegrations/src/main/res/layout/activity_entrance.xml`,
  },
  {
    lang: "xml",
    name: "views-lots-of-cards",
    url: `${viewsWidgets}/ConstraintLayoutExamples/motionlayoutintegrations/src/main/res/layout/lots_of_cards.xml`,
  },
  { lang: "xml", name: "xerces-design", url: `${xerces}/design/xml/design.xml` },
  { lang: "xml", name: "xerces-schedule", url: `${xerces}/design/xml/schedule.xml` },
  { lang: "xml", name: "xerces-xni-config", url: `${xerces}/docs/xni-config.xml` },
  {
    lang: "yaml",
    name: "airflow-compose",
    url: `${airflow}/airflow-core/docs/howto/docker-compose/docker-compose.yaml`,
  },
  {
    lang: "yaml",
    name: "checkout-test",
    url: `${checkout}/.github/workflows/test.yml`,
  },
  { lang: "yaml", name: "coverage", text: yamlCoverage },
  {
    lang: "yaml",
    name: "petstore-openapi",
    url: `${petstore}/src/main/resources/openapi.yaml`,
  },
  {
    lang: "yaml",
    name: "prometheus-config",
    url: `${prometheus}/documentation/examples/prometheus.yml`,
  },
  {
    lang: "yaml",
    name: "ripgrep-ci",
    url: `${ripgrep}/.github/workflows/ci.yml`,
  },
  { lang: "yaml", name: "sample", url: `${samples}/yaml.sample` },
  { lang: "yaml", name: "yaml-test-suite-c4hz", url: `${yamlTestSuite}/C4HZ/in.yaml` },
  { lang: "yaml", name: "yaml-test-suite-kk5p", url: `${yamlTestSuite}/KK5P/in.yaml` },
  { lang: "yaml", name: "yaml-test-suite-w4tn", url: `${yamlTestSuite}/W4TN/in.yaml` },
  // Shiki's Markdown grammar has no Zig fence, so no Markdown input embeds Zig.
  { lang: "zig", name: "coverage", text: zigCoverage },
  { lang: "zig", name: "sample", url: `${samples}/zig.sample` },
  { lang: "zig", name: "std-allocator", url: `${zig}/lib/std/mem/Allocator.zig` },
  { lang: "zig", name: "std-fmt", url: `${zig}/lib/std/fmt.zig` },
  { lang: "zig", name: "zls-build", url: `${zls}/build.zig` },
  { lang: "zig", name: "zls-offsets", url: `${zls}/src/offsets.zig` },
];

/** The fidelity input of each language Shiki 4.6.2 has no sample for.
 * `tests/oracle/SOURCES.md` records their licences. */
export const standIns: Record<string, string> = {
  "git-commit": `${vscodeColorizeFixtures}/COMMIT_EDITMSG`,
  "git-rebase": `${vscodeColorizeFixtures}/git-rebase-todo`,
  "html-derivative": `${h5bp}/src/index.html`,
  "nextflow-groovy": `${vscodeColorizeFixtures}/test.groovy`,
};
