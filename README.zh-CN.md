# SonoCode

用声音传文件。发送端用扬声器播放文件，接收端用麦克风收听，逐字节还原。不需要网络、配对，也没有回传信道：接收端随时可以开始，漏听一两秒也不损失任何东西。

[English](README.md) · [协议规范](docs/PROTOCOL.zh-CN.md) · [测试向量](test/vectors/sonocode-vectors.json) · <https://sonocode.link>

## 听起来像什么

像智能音箱配网，不像调制解调器。640 个子载波每一个都在传数据，但它们的响度经过编排。默认的**声波**音色就是数据的声音：每个符号一声纯净的“滴”（每秒约九声），在 1.8–4.4 kHz 的 A 大调五声音阶上跳动，夹着低音区的“咕噜”颤音和双音，衬着轻柔的空五度；每段两秒的乐句都以同一个上行的三音 A6–E7–A7 开头，这就是 SonoCode 的标志音。它不降低速度：每档速度需要的信号与精灵相同，或低至多 0.8 dB（规范附录 C）。**精灵**音色是一段舒缓、像铃声一样的五声音阶旋律（每秒约五个音，音区偏低），衬着每两秒变换一次的温暖、梦幻的和弦：Am(add9)、Fmaj7、C(add9)、G6。频谱每倍频程下降 6 dB，在人耳最敏感处再压低，9 kHz 以上没有声音；相邻符号之间交叉淡化，开始和停止都有淡入淡出。**风铃**更明亮（轻快的大调琶音）；**朴素**是轻柔的沙沙声，传得稍远一些。接收端不关心用哪种：音色完全由发送端决定。试听样本在 [`samples/`](samples)；首页的“试听”用真实编码器现场生成。

## 速度

| 档位 | 调制 | 有效速率 | 适用场景 |
|---|---|---|---|
| 稳健 | DBPSK，码率 1/2 | 251 B/s | 很吵的环境，或距离一米以上 |
| 标准 | DQPSK，码率 2/3 | 670 B/s | 有噪音的房间，手机靠近扬声器 |
| 快（默认） | D8PSK，码率 2/3 | 1089 B/s | 多数房间，手机靠近扬声器 |
| 极快 | D16PSK，码率 3/4 | 1676 B/s | 安静房间，两台设备并排 |
| 极限 | D16PSK，码率 5/6 | 1843 B/s | 安静的桌面，相距一掌 |

接收端自动识别发送速度，信号够好时会提示可以更快。发送端在传输中途换档，接收端不丢进度。一条短消息一帧（2 秒）送达。文件最大 32 MB。

## 原理

1. 文件可选 DEFLATE 压缩，切成 168 字节的源符号。类 Raptor 喷泉码由它们生成无穷无尽的新数据包，任意约 K + 2 个包即可还原。
2. 每帧携带若干数据包：Reed–Solomon 码字，字节交织，再用 Wi-Fi 和 DVB 使用的 K = 7 卷积码编码（码率 1/2 到 5/6），由比特交织器打散到整帧。
3. 比特调制 1.5–9 kHz 之间的 640 个子载波（OFDM，48 kHz，85 ms 符号加 21 ms 循环前缀吸收回声），采用时间方向的差分相移键控：房间、扬声器、麦克风的影响在相邻符号之间抵消，不需要信道估计。
4. 每帧以两个相同的符号开头，经过任何回声后仍保持周期性，所以在任何房间都能被找到。接收端随后跟踪定时（手在移动）和两台设备的时钟差（重采样），按实测质量给每个子载波加权，用软判决译码。

[协议规范](docs/PROTOCOL.zh-CN.md) 给出全部细节、参考接收端和实测门限。

## 试用

在线：<https://sonocode.link>。一台设备打开“发送”，另一台打开“接收”。自己运行网页（SvelteKit，位于 [`src/website`](src/website/README.md)）：

```sh
cd src/website && bun install
bun run dev            # http://localhost:5173（localhost 下可以使用麦克风）
bun run dev:https      # https://<局域网 IP>:5173，供手机访问（自签名证书）
bun run build          # 预渲染页面和 Cloudflare Worker
```

## 原生 App

iPhone、Android 和桌面端（macOS、Windows、Linux）共用一个 Rust 核心（[`src/app`](src/app)，基于协议的 [Rust 实现](src/rust)）；各平台外壳只负责绘制界面、驱动扬声器和麦克风（[接口约定](src/app/SHELLS.md)）。

| App | 外壳 | 构建与运行 | 说明 |
|---|---|---|---|
| iOS 17+ | SwiftUI，AVAudioEngine | `src/ios/scripts/run.sh`（真机），`src/ios/scripts/sim.sh`（模拟器） | [src/ios](src/ios/README.md) |
| Android 10+ | Jetpack Compose，AudioTrack / AudioRecord | `cd src/android && ./gradlew :app:installDebug` | [src/android](src/android/README.md) |
| macOS、Windows、Linux | GPUI，cpal | `cd src/desktop && cargo run --release` | [src/desktop](src/desktop/README.md) |

## 在你的项目中使用

协议库是 [`src/core`](src/core)：纯 ES 模块，无依赖，无需构建，可在浏览器、Node、Deno、Bun 中运行。

```js
import { Sender, AudioReceiver, preparePayload, SPEEDS } from './src/core/transfer.js';

// 发送端：48 kHz 单声道采样，每次一帧（2 秒），无限循环
const tx = new Sender(await preparePayload(bytes, 'notes.txt'), { ...SPEEDS.fast, style: 'genie' });
const chunk = tx.nextChunk(); // Float32Array，首尾相接地播放

// 接收端：送入任意长度的 48 kHz 麦克风采样
const rx = new AudioReceiver();
await rx.push(samples);
const file = rx.result(); // 文件完整且校验通过时返回一次 { name, bytes }
```

所有集成都要遵守（协议 §11–§12）：保留接收端的资源上限；不要把收到的文件名当作路径；把内容当作来源不明的文件处理。

## 测试

```sh
npm test                 # 向量、Reed–Solomon、喷泉码、传输、经信道模拟器的物理层
node test/phy-sim.js     # 每种调制经过每种模拟信道（房间、噪声、时钟偏差、突发噪声）
node test/thresholds.js  # 每档速度需要的信噪比
node test/air.js 8       # 在 Mac 上真实空中测试：自己的扬声器到自己的麦克风
node test/air-file.js fast 20000 bin   # 空中传一个完整文件
cd src/website && bun run test:e2e     # Chromium 用虚拟麦克风接收
```

## 许可证

MIT。数据包、描述符和喷泉码层来自同一作者的屏幕到相机协议 [Lumen Code](https://lumencode.link)。
