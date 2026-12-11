// The two languages of the site. Every string on a page comes from here, so the pages are
// pre-rendered in both languages (English at /, Chinese at /zh) with their text in the HTML.

export type Lang = 'en' | 'zh';
export const LANGS: Lang[] = ['en', 'zh'];

const en = {
	brand: 'SonoCode',
	titleHome: 'SonoCode — send files with sound',
	descHome:
		'Send text and files from one device to another with sound: a speaker plays, a microphone listens. No network, no pairing, no app to install. Open protocol, MIT licence.',
	titleSend: 'Send — SonoCode',
	descSend:
		'Play a file or a message as sound from this device. Another device receives it with its microphone. Nothing leaves the two devices.',
	titleRecv: 'Receive — SonoCode',
	descRecv:
		'Receive a file or a message with this device’s microphone from a SonoCode sender nearby. Nothing leaves the two devices.',
	home: 'Home',
	send: 'Send',
	receive: 'Receive',
	goSend: 'Send',
	goRecv: 'Receive',
	buildLabel: 'Version',
	specLink: 'Protocol',
	ghLink: 'Source on GitHub',
	privacyLink: 'Privacy',
	termsLink: 'Terms',
	langName: '中文',
	langTitle: '切换到中文',

	// home
	heroTitle: 'Send files with sound.',
	heroSub:
		'One device plays soft, chirping beeps; another listens with its microphone and rebuilds the file, byte for byte. No Wi-Fi, no Bluetooth, no pairing, no account.',
	heroNote: 'Works in the browser on phones and computers. Nothing is uploaded.',
	howTitle: 'How it works',
	how1T: 'Choose a file or type a message',
	how1D: 'On the sending device, open Send. Text is sent as a message; any file works.',
	how2T: 'Play it',
	how2D:
		'The speaker plays the data as soft beeps and chirps, with new data every second, until you stop it.',
	how3T: 'Listen on the other device',
	how3D:
		'Open Receive and allow the microphone. Start any time: every second of sound carries new data, and nothing has to be heard twice.',
	whyTitle: 'Built to be simple, stable and fast',
	why1T: 'Up to 1.8 KB/s through the air',
	why1D:
		'640 tones at once (OFDM) between 1.5 and 9 kHz, with a strong error-correcting code. A short message arrives in about two seconds.',
	why2T: 'A sound you will recognise',
	why2D:
		'Every tone carries data, but their loudness is shaped into soft, pure beeps that hop over a pentatonic scale, like a smart speaker pairing, and every two seconds open with the same rising three-note call: the SonoCode sound mark. No shrill highs. Prefer music? Choose Genie, a slow, dreamy melody.',
	why3T: 'Survives a real room',
	why3D:
		'A 21 ms guard interval absorbs echoes, a missed second costs nothing (fountain code), and the two devices’ clocks do not need to agree.',
	why4T: 'One-way and private',
	why4D:
		'No network and no return channel. The file goes from one device to the other through the air, and is checked (CRC-32) before it is shown.',
	speedsTitle: 'Five speeds',
	speedsDesc:
		'The sender chooses; the receiver detects it and tells you when the signal is good enough for a faster one.',
	tableSpeed: 'Speed',
	tableRate: 'Payload rate',
	tableUse: 'Good for',
	useRobust: 'loud rooms, or a metre or more away',
	useNormal: 'noisy rooms, phone near the speaker',
	useFast: 'most rooms, phone near the speaker',
	useFastest: 'quiet room, devices side by side',
	useMax: 'quiet desk, speaker and microphone a hand apart',
	openTitle: 'An open protocol',
	openDesc:
		'SonoCode is specified in full, with a reference implementation in plain JavaScript and no dependencies. Build your own sender or receiver.',
	faqTitle: 'Questions',
	faq1Q: 'How far apart can the devices be?',
	faq1A:
		'At normal volume, from side by side to about a metre; with Robust and the volume up, farther in a quiet room. The receiver shows the signal quality as you move.',
	faq2Q: 'Is it loud?',
	faq2A:
		'It does not have to be. Moderate volume is enough when the devices are close. The receiver tells you when the signal is weak.',
	faq3Q: 'How big can a file be?',
	faq3A:
		'Up to 32 MB. Sound is slower than a network: it is best for messages, links, keys, notes and small files. 100 KB takes about a minute and a half at Fast.',
	faq4Q: 'Can others hear it?',
	faq4A:
		'Anyone with a receiver in the same room can decode it, as with a QR code on a screen. Do not send secrets in a room with strangers.',

	// send
	sendTitle: 'Send',
	tabFile: 'File',
	tabText: 'Text',
	dropTitle: 'Choose a file',
	dropDesc: 'Drop it here, paste it, or tap to choose.',
	choose: 'Choose file',
	textPh: 'Type or paste a message',
	sendText: 'Play message',
	speed: 'Speed',
	speedRobust: 'Robust',
	speedNormal: 'Normal',
	speedFast: 'Fast',
	speedFastest: 'Fastest',
	speedMax: 'Max',
	volume: 'Volume',
	sound: 'Sound',
	styleSignal: 'Signal',
	styleGenie: 'Genie',
	styleMusic: 'Chimes',
	stylePlain: 'Plain',
	styleTip:
		'Signal: the beeps of data, each phrase opening with the SonoCode call. Genie: warm and soft. Chimes: bright. Plain: soft noise, reaches a little farther.',
	listen: 'Listen to a sample',
	stopListen: 'Stop the sample',
	preparing: 'Preparing…',
	playing: 'Playing',
	paused: 'Paused',
	pause: 'Pause',
	play: 'Play',
	close: 'Stop',
	onePass: 'Arrives in about',
	onAir: 'On the air',
	played: 'Played',
	message: 'Message',
	sendTip:
		'Turn the volume up and hold the receiving device near this speaker. The sound repeats with new data until you stop it.',
	iosTip: 'On iPhone, check that the ring switch is not on silent.',
	chars: 'characters',

	// receive
	recvTitle: 'Receive',
	recvStartTitle: 'Listen for a sender',
	recvStartDesc:
		'Allow the microphone, then hold this device near the sending speaker. You can start before or after the sender.',
	recvStart: 'Start listening',
	recvStop: 'Stop',
	listening: 'Listening…',
	waiting: 'No signal yet. Bring the devices closer, or turn the sender’s volume up.',
	heard: 'Signal found',
	weakSignal: 'Signal weak',
	level: 'Level',
	quality: 'Signal',
	senderSpeed: 'Sender speed',
	receivedOf: 'received',
	eta: 'about {t} left',
	rateNow: 'Rate',
	clock: 'Clock offset',
	adviceWeak:
		'Weak signal: move closer, raise the sender’s volume, or choose Robust on the sender.',
	adviceFaster: 'Strong signal: the sender can choose {s}.',
	adviceOk: 'Good signal.',
	denied: 'Microphone access was refused. Allow it in the browser’s site settings, then try again.',
	failed: 'Could not start the microphone.',
	tryAgain: 'Try again',
	checksum: 'A file did not pass its check and is being received again.',
	doneIn: 'Received in {t}',
	copy: 'Copy',
	copied: 'Copied',
	save: 'Save',
	open: 'Open',
	again: 'Receive another',
	unnamed: 'file',
	notSecure: 'The microphone needs a secure page (https).'
};

type Dict = Record<keyof typeof en, string>;

const zh: Dict = {
	brand: 'SonoCode',
	titleHome: 'SonoCode — 用声音传文件',
	descHome:
		'用声音把文字和文件从一台设备传到另一台：扬声器播放，麦克风接收。不需要网络、配对，也不用装 App。开放协议，MIT 许可。',
	titleSend: '发送 — SonoCode',
	descSend: '在这台设备上把文件或消息播放成声音，另一台设备用麦克风接收。数据不离开这两台设备。',
	titleRecv: '接收 — SonoCode',
	descRecv: '用这台设备的麦克风，接收附近 SonoCode 发送端播放的文件或消息。数据不离开这两台设备。',
	home: '首页',
	send: '发送',
	receive: '接收',
	goSend: '发送',
	goRecv: '接收',
	buildLabel: '版本',
	specLink: '协议',
	ghLink: 'GitHub 源码',
	privacyLink: '隐私',
	termsLink: '条款',
	langName: 'English',
	langTitle: 'Switch to English',

	heroTitle: '用声音传文件。',
	heroSub:
		'一台设备播放一串轻快的“滴嘟”声，另一台用麦克风收听，逐字节还原文件。不需要 Wi-Fi、蓝牙、配对或账号。',
	heroNote: '手机和电脑的浏览器都能用，什么都不上传。',
	howTitle: '怎么用',
	how1T: '选文件，或输入一段话',
	how1D: '在发送设备上打开“发送”。文字作为消息发送，任何文件都可以。',
	how2T: '播放',
	how2D: '扬声器把数据播放成轻柔的“滴嘟”声，每一秒都带着新数据，直到你停止。',
	how3T: '在另一台设备上收听',
	how3D: '打开“接收”并允许麦克风。随时开始都行：每一秒声音都带着新数据，不需要重听。',
	whyTitle: '简单、稳定、快',
	why1T: '空中传输最高 1.8 KB/s',
	why1D: '在 1.5–9 kHz 之间同时使用 640 个音调（OFDM），配合强纠错码。一条短消息大约两秒送达。',
	why2T: '一听就认得出的声音',
	why2D:
		'每个音调都在传数据，但它们的响度被编排成在五声音阶上跳动的纯净“滴嘟”声，就像智能音箱配网时那样；每两秒都以同一个上行的三音开头，这就是 SonoCode 的标志音。没有刺耳的高音。更喜欢音乐？可以选“精灵”，一段舒缓梦幻的旋律。',
	why3T: '适应真实房间',
	why3D: '21 毫秒的保护间隔吸收回声；漏听一秒也不损失（喷泉码）；两台设备的时钟不必一致。',
	why4T: '单向、私密',
	why4D: '没有网络，也没有回传信道。文件经空气从一台设备到另一台，显示之前先做 CRC-32 校验。',
	speedsTitle: '五档速度',
	speedsDesc: '由发送端选择；接收端自动识别，并在信号够好时提示可以更快。',
	tableSpeed: '速度',
	tableRate: '有效速率',
	tableUse: '适用场景',
	useRobust: '很吵的环境，或距离一米以上',
	useNormal: '有噪音的房间，手机靠近扬声器',
	useFast: '多数房间，手机靠近扬声器',
	useFastest: '安静房间，两台设备并排',
	useMax: '安静的桌面，扬声器和麦克风相距一掌',
	openTitle: '开放协议',
	openDesc:
		'SonoCode 有完整的规范，以及一个无依赖的纯 JavaScript 参考实现。你可以自己做发送端或接收端。',
	faqTitle: '常见问题',
	faq1Q: '两台设备能离多远？',
	faq1A:
		'正常音量下，从并排到大约一米；用“稳健”并调高音量，安静房间里可以更远。移动时接收端会实时显示信号质量。',
	faq2Q: '声音大吗？',
	faq2A: '不必很大。设备靠近时，中等音量就够了。信号弱时接收端会提示。',
	faq3Q: '文件能多大？',
	faq3A:
		'最大 32 MB。声音比网络慢，最适合消息、链接、密钥、笔记和小文件。100 KB 用“快”大约一分半钟。',
	faq4Q: '别人能听到吗？',
	faq4A: '同一房间里有接收端的人都能解码，就像屏幕上的二维码。不要在有陌生人的房间里传机密。',

	sendTitle: '发送',
	tabFile: '文件',
	tabText: '文字',
	dropTitle: '选择文件',
	dropDesc: '拖到这里、粘贴，或点击选择。',
	choose: '选择文件',
	textPh: '输入或粘贴一段消息',
	sendText: '播放消息',
	speed: '速度',
	speedRobust: '稳健',
	speedNormal: '标准',
	speedFast: '快',
	speedFastest: '极快',
	speedMax: '极限',
	volume: '音量',
	sound: '音色',
	styleSignal: '声波',
	styleGenie: '精灵',
	styleMusic: '风铃',
	stylePlain: '朴素',
	styleTip:
		'声波：清脆的“滴嘟”数据声，每段以 SonoCode 的标志音开头；精灵：温暖柔和；风铃：明亮；朴素：轻柔的沙沙声，传得稍远一些。',
	listen: '试听',
	stopListen: '停止试听',
	preparing: '正在准备…',
	playing: '正在播放',
	paused: '已暂停',
	pause: '暂停',
	play: '播放',
	close: '停止',
	onePass: '预计送达',
	onAir: '传输量',
	played: '已播放',
	message: '消息',
	sendTip: '调高音量，把接收设备靠近这台设备的扬声器。声音会带着新数据一直重复，直到你停止。',
	iosTip: 'iPhone 上请确认侧边静音开关没有打开。',
	chars: '字',

	recvTitle: '接收',
	recvStartTitle: '收听发送端',
	recvStartDesc: '允许使用麦克风，然后把这台设备靠近发送端的扬声器。先开始或后开始都可以。',
	recvStart: '开始收听',
	recvStop: '停止',
	listening: '正在收听…',
	waiting: '还没有信号。让两台设备靠近一些，或调高发送端音量。',
	heard: '已收到信号',
	weakSignal: '信号弱',
	level: '音量',
	quality: '信号',
	senderSpeed: '发送速度',
	receivedOf: '已接收',
	eta: '还需约 {t}',
	rateNow: '速率',
	clock: '时钟偏差',
	adviceWeak: '信号弱：靠近一些、调高发送端音量，或在发送端选择“稳健”。',
	adviceFaster: '信号很好：发送端可以选择“{s}”。',
	adviceOk: '信号良好。',
	denied: '麦克风权限被拒绝。请在浏览器的网站设置中允许，然后重试。',
	failed: '无法启动麦克风。',
	tryAgain: '重试',
	checksum: '有一个文件没有通过校验，正在重新接收。',
	doneIn: '用时 {t}',
	copy: '复制',
	copied: '已复制',
	save: '保存',
	open: '打开',
	again: '再接收一个',
	unnamed: '文件',
	notSecure: '麦克风需要安全页面（https）。'
};

export const DICT = { en, zh };
export type Key = keyof typeof en;

export function t(lang: Lang, key: Key, vars?: Record<string, string | number>): string {
	let s: string = DICT[lang][key] ?? DICT.en[key] ?? key;
	if (vars) for (const [k, v] of Object.entries(vars)) s = s.replace(`{${k}}`, String(v));
	return s;
}

/** The site's pages, by their path after the language prefix. */
export type Page = '' | 'send' | 'recv' | 'privacy' | 'terms';

/** The address of a page in a language: '/', '/send', '/zh', '/zh/send'. */
export function path(lang: Lang, page: Page): string {
	return lang === 'zh' ? `/zh${page ? `/${page}` : ''}` : `/${page}`;
}

export const htmlLang = (lang: Lang) => (lang === 'zh' ? 'zh-CN' : 'en');
