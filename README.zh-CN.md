# SonoCode

用声音传消息和文件。发送端用扬声器播放，接收端用麦克风收听，逐字节还原。不需要网络、配对，也没有回传信道：接收端随时可以开始，漏听一段声音也不损失任何东西。

每个声音都是一条标准的 [ggwave](https://github.com/ggerganov/ggwave) 消息。ggwave 由 Georgi Gerganov 开发（MIT 许可证），是 SonoCode 的物理层；SonoCode 在它之上为文件加了一层数据包和喷泉码。

[English](README.md) · [协议规范](docs/PROTOCOL.zh-CN.md) · [测试向量](test/vectors/sonocode-vectors.json) · <https://sonocode.link>

## 听起来像什么

就是 ggwave 的声音：一串串短促的纯音，每次 6 个，在 1.9–6.3 kHz 之间，底下没有噪声。每条消息以一个 16 音的标记开始和结束（各约三分之一秒），消息之间留 0.1 s 静音。三档速度用的是同样的音调，只是每组音调的时长不同（192、128 或 64 ms）。

试听样本在 [`samples/`](samples)：`robust.mp3`、`normal.mp3` 和 `fast.mp3`，分别是三档速度下 10 秒的文件传输，由真实编码器生成（`node test/tools/samples.js`）。

## 消息与文件

- **短文本**（不超过 140 字节的 UTF-8）作为一条普通 ggwave 消息发送，重复播放直到你停止。它和任何 ggwave 应用发出的消息完全一样，所以其他 ggwave 应用能收到；它们发的文本，SonoCode 也能收。“快”档下 30 字节的文本约需 1.7 s。
- **文件或较长的文本**拆成 128 字节的喷泉码数据包，每条 ggwave 消息一个（加上包头、CRC 和标记字节 0xF5 共 136 字节）。每条消息都带着新数据：漏听一条也不损失，接收端随时可以开始。文件最大 32 MB，但声音很慢：SonoCode 最适合消息、链接、密码和小文件。

## 速度

| 档位 | ggwave 协议 | 文件速率 | 30 字节文本 | 适用场景 |
|---|---|---|---|---|
| 稳健 | Normal | 9.65 B/s | 3.7 s | 嘈杂的房间，或距离一米以上 |
| 标准 | Fast | 14.06 B/s | 2.7 s | 多数房间 |
| 快（默认） | Fastest | 25.9 B/s | 1.7 s | 两台设备靠近时 |

文件速率按每条包消息的 128 个载荷字节计算；文件描述符占九条消息中的一条。一个 600 字节的文件在“快”档下需要 6 条消息，约 30 秒。接收端能识别全部三档速度；发送端在传输中途换档，接收端不丢进度。

## 原理

1. 能放进一条 ggwave 消息的短文本原样发送。
2. 其他内容可选 DEFLATE 压缩，切成 128 字节的源符号。类 Raptor 喷泉码由它们生成无穷无尽的新数据包，任意约 K + 2 个包即可还原 K 个符号的文件。
3. 每个数据包（传输 ID、块号和符号号、128 字节、CRC-16）前面加字节 0xF5。这个字节从不出现在 UTF-8 中，所以接收端看首字节就能区分数据包和文本。文件描述符（名称、大小、CRC-32）以同样方式发送，位于第一条消息，此后每九条一次。
4. ggwave 把每条消息变成声音：开始标记；长度和带 Reed–Solomon 校验的字节，每次 3 个字节，表现为 6 个音调；结束标记。全程 48 kHz；其他采样率由各平台自行转换。
5. 接收端解码 ggwave 消息，显示普通文本，把数据包交给喷泉解码器，文件通过 CRC-32 校验后交付。

[协议规范](docs/PROTOCOL.zh-CN.md) 给出全部细节和实测结果。

## 试用

在线：<https://sonocode.link>。一台设备打开“发送”，另一台打开“接收”。自己运行网页（SvelteKit，位于 [`src/website`](src/website/README.md)）：

```sh
cd src/website && bun install
bun run dev            # http://localhost:5173（localhost 下可以使用麦克风）
bun run dev:https      # https://<局域网 IP>:5173，供手机访问（自签名证书）
bun run build          # 预渲染页面和 Cloudflare Worker
```

## 原生 App

iPhone、Android 和桌面端（macOS、Windows、Linux）共用一个 Rust 核心（[`src/app`](src/app)，基于协议的 [Rust 实现](src/rust)）；各平台外壳只负责绘制界面、驱动扬声器和麦克风（[接口约定](src/app/SHELLS.md)）。Rust crate 用 `cc` 编译 ggwave 的 C++ 代码（[`third_party/ggwave`](third_party/ggwave)），所以各 App 需要链接 C++ 标准库：iOS 上是 libc++（在 [`src/ios/SonoCoreKit/Package.swift`](src/ios/SonoCoreKit/Package.swift) 中声明），Android 上是 NDK 的静态 libc++。

| App | 外壳 | 构建与运行 | 说明 |
|---|---|---|---|
| iOS 17+ | SwiftUI，AVAudioEngine | `src/ios/scripts/run.sh`（真机），`src/ios/scripts/sim.sh`（模拟器） | [src/ios](src/ios/README.md) |
| Android 10+ | Jetpack Compose，AudioTrack / AudioRecord | `cd src/android && ./gradlew :app:installDebug` | [src/android](src/android/README.md) |
| macOS、Windows、Linux | GPUI，cpal | `cd src/desktop && cargo run --release` | [src/desktop](src/desktop/README.md) |

## 在你的项目中使用

协议库是 [`src/core`](src/core)：纯 ES 模块，无需构建。它唯一的依赖是 ggwave 官方的 WebAssembly 构建，内置在 [`src/core/vendor/ggwave.js`](src/core/vendor/ggwave.js) 中，模块已嵌入，不会联网下载。可在浏览器、Node、Deno、Bun 中运行。

```js
import { Sender, AudioReceiver, preparePayload, SPEEDS } from './src/core/transfer.js';

// 发送端：48 kHz 单声道采样，每次一条 ggwave 消息（加 0.1 s 静音），无限循环。
// 传入 { message: true } 时，不超过 140 字节的文本作为一条普通 ggwave 消息发送。
const tx = new Sender(await preparePayload(bytes, 'notes.txt', { message: false }), SPEEDS.fast);
const chunk = tx.nextChunk(); // Float32Array，首尾相接地播放

// 接收端：送入任意长度的 48 kHz 麦克风采样
const rx = new AudioReceiver();
await rx.push(samples);
const got = rx.result(); // 文件完整且校验通过时返回一次 { name, bytes }；
                         // 普通文本返回 { name: 'message.txt', bytes, message: true }；
                         // 文件校验失败时返回 { error: 'checksum', name }
rx.free();               // ggwave 最多只保留几个实例：用完的接收端要释放
```

`preparePayload` 会加载 ggwave，所以要在它之后再创建 `Sender`。所有集成都要遵守（协议 §9–§10）：保留接收端的资源上限；不要把收到的文件名当作路径；把内容（包括普通文本）当作来源不明的内容处理。

## 仓库结构

```
docs/PROTOCOL.zh-CN.md           协议规范（英文：docs/PROTOCOL.md）
third_party/ggwave/              ggwave，Georgi Gerganov 著（MIT）：提交 060aec7 的 C++ 库
src/core/                        JavaScript 参考实现
  ggwave.js                        物理层：编码一条消息、流式解码器，48 kHz
  vendor/ggwave.js                 ggwave 官方 WebAssembly 构建（npm ggwave 0.4.0）
  transfer.js                      消息、发送端、接收端状态机、AudioReceiver、速度
  packet.js, fountain.js           数据包和文件描述符、喷泉码
  inflate.js                       带输出上限的原始 DEFLATE 解压
  resample.js                      采样率转换，用于不是 48 kHz 的麦克风
  util.js                          CRC-32、CRC-16、mix32、Rng
src/rust/                        Rust 实现（编译 third_party/ggwave），与 src/core 逐位一致
src/app/                         原生 App 共用的核心（状态机、音频运行时、uniffi）
src/ios/ src/android/ src/desktop/   各平台外壳（SwiftUI、Jetpack Compose、GPUI）
src/website/                     网页版（SvelteKit，Cloudflare）：首页、发送、接收，中英文
samples/                         robust.mp3、normal.mp3、fast.mp3：三档速度下的文件传输
test/                            测试向量、喷泉码和传输测试、声学信道模拟器、
                                 JS <-> Rust、空中测试（macOS）、冲激响应测量
```

## 测试

```sh
npm test                               # 向量、喷泉码、经信道模拟器的传输、JS <-> Rust
node test/air-file.js fast 600         # 在 Mac 上空中传一个 600 字节的文件：自己的扬声器到自己的麦克风
node test/air-file.js fast "Hello"     # 空中传一条短文本，作为一条普通 ggwave 消息
node test/tools/samples.js             # 生成 samples/*.mp3（需要 ffmpeg）
cd src/rust && cargo test --release    # 用测试向量检验 Rust 实现
cd src/website && bun run test:e2e     # Chromium 用虚拟麦克风接收
```

空中测试会用 `test/tools/record.swift` 构建录音工具。

## 许可证

MIT。物理层是 Georgi Gerganov 的 [ggwave](https://github.com/ggerganov/ggwave)，MIT 许可证（[`third_party/ggwave/LICENSE`](third_party/ggwave/LICENSE)；其中 Mike Lubinets 的 Reed–Solomon 代码另附自己的 MIT 许可证）。数据包、描述符和喷泉码层来自同一作者的屏幕到相机协议 [Lumen Code](https://lumencode.link)。
