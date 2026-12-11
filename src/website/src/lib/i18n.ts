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
		'One device plays a quick run of crisp beeps; another listens with its microphone and rebuilds the message or file, byte for byte. No Wi-Fi, no Bluetooth, no pairing, no account.',
	heroNote: 'Works in the browser on phones and computers. Nothing is uploaded.',
	howTitle: 'How it works',
	how1T: 'Choose a file or type a message',
	how1D: 'On the sending device, open Send. Text is sent as a message; any file works.',
	how2T: 'Play it',
	how2D:
		'The speaker plays it as short runs of pure tones, standard ggwave messages, until you stop it.',
	how3T: 'Listen on the other device',
	how3D:
		'Open Receive and allow the microphone. Start any time: a short message arrives in about two seconds, and every message of a file carries new data, so nothing has to be heard twice.',
	whyTitle: 'Built to be simple, robust and pleasant',
	why1T: 'The sound of ggwave',
	why1D:
		'Six pure tones at a time between 1.9 and 6.4 kHz, no noise. Every sound is a standard ggwave message: a short text sent by SonoCode reaches any ggwave app, and SonoCode receives theirs.',
	why2T: 'Files, not just messages',
	why2D:
		'Files and long texts go as fountain-coded packets of 128 bytes, one per message: up to 26 B/s, and files of any size up to 32 MB; a missed message is replaced by any later one.',
	why3T: 'Survives a real room',
	why3D:
		'ggwave’s error correction in every message, and a fountain code across them: a missed message costs nothing, and the receiver can start at any time.',
	why4T: 'One-way and private',
	why4D:
		'No network and no return channel. The file goes from one device to the other through the air, and is checked (CRC-32) before it is shown.',
	speedsTitle: 'Three speeds',
	speedsDesc:
		'ggwave’s three audible speeds. The sender chooses; the receiver understands all of them.',
	tableSpeed: 'Speed',
	tableRate: 'File rate',
	tableUse: 'Good for',
	useRobust: 'noisy rooms, or a metre or more away',
	useNormal: 'most rooms',
	useFast: 'devices close together',
	openTitle: 'An open protocol',
	openDesc:
		'SonoCode is specified in full: standard ggwave messages, and on top of them a packet and fountain layer with a reference implementation in plain JavaScript. Build your own sender or receiver.',
	faqTitle: 'Questions',
	faq1Q: 'How far apart can the devices be?',
	faq1A:
		'At normal volume, from side by side to a metre or two; with Robust and the volume up, farther in a quiet room.',
	faq2Q: 'Is it loud?',
	faq2A: 'It does not have to be. Moderate volume is enough when the devices are close.',
	faq3Q: 'How big can a file be?',
	faq3A:
		'Up to 32 MB, but sound is slow: it is best for messages, links, keys, notes and small files. 1 KB takes about a minute at Fast; a short message, two seconds.',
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
	speedTip:
		'Robust: slowest, best against noise and echo. Fast: for devices close together. The sound is standard ggwave: other ggwave apps receive short messages too.',
	volume: 'Volume',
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
		'Turn the volume up and hold the receiving device near this speaker. The sound repeats until you stop it.',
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
	messages: 'Messages heard',
	receivedOf: 'received',
	eta: 'about {t} left',
	rateNow: 'Rate',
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
		'一台设备发出一串清脆的“嘀嘟”声，另一台用麦克风收听，逐字节还原消息或文件。不需要 Wi-Fi、蓝牙、配对或账号。',
	heroNote: '手机和电脑的浏览器都能用，什么都不上传。',
	howTitle: '怎么用',
	how1T: '选文件，或输入一段话',
	how1D: '在发送设备上打开“发送”。文字作为消息发送，任何文件都可以。',
	how2T: '播放',
	how2D: '扬声器把它播放成一串串纯净的音调，也就是标准的 ggwave 消息，直到你停止。',
	how3T: '在另一台设备上收听',
	how3D:
		'打开“接收”并允许麦克风。随时开始都行：一条短消息大约两秒送达；文件的每条消息都带着新数据，不需要重听。',
	whyTitle: '简单、可靠、好听',
	why1T: 'ggwave 的声音',
	why1D:
		'每次 6 个纯音，在 1.9–6.4 kHz 之间，没有噪声。每个声音都是标准的 ggwave 消息：SonoCode 发出的短消息，任何 ggwave 应用都能收到；它们发的，SonoCode 也能收。',
	why2T: '不只是消息，还有文件',
	why2D:
		'文件和长文本拆成 128 字节的喷泉码数据包，每条消息一个：最高 26 B/s，文件最大 32 MB；漏掉的消息由后面任何一条补上。',
	why3T: '适应真实房间',
	why3D: '每条消息自带 ggwave 的纠错，消息之间再用喷泉码：漏听一条也不损失，接收端随时都能开始。',
	why4T: '单向、私密',
	why4D: '没有网络，也没有回传信道。文件经空气从一台设备到另一台，显示之前先做 CRC-32 校验。',
	speedsTitle: '三档速度',
	speedsDesc: '就是 ggwave 的三档可听速度。由发送端选择；接收端都能识别。',
	tableSpeed: '速度',
	tableRate: '文件速率',
	tableUse: '适用场景',
	useRobust: '嘈杂的房间，或距离一米以上',
	useNormal: '多数房间',
	useFast: '两台设备靠近时',
	openTitle: '开放协议',
	openDesc:
		'SonoCode 有完整的规范：底层是标准的 ggwave 消息，上面是数据包和喷泉码层，并有纯 JavaScript 的参考实现。你可以自己做发送端或接收端。',
	faqTitle: '常见问题',
	faq1Q: '两台设备能离多远？',
	faq1A: '正常音量下，从并排到一两米；选“稳健”并调高音量，在安静的房间里可以更远。',
	faq2Q: '声音大吗？',
	faq2A: '不必很大。设备靠近时，中等音量就够了。',
	faq3Q: '文件能多大？',
	faq3A:
		'最大 32 MB，但声音很慢：最适合消息、链接、密钥、笔记和小文件。“快”档下 1 KB 大约一分钟；一条短消息只要两秒。',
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
	speedTip:
		'稳健：最慢、最耐噪声和回声；快：适合两台设备靠近时。声音是标准的 ggwave，其他 ggwave 应用也能收到短消息。',
	volume: '音量',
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
	sendTip: '调高音量，把接收设备靠近这台设备的扬声器。声音会一直重复，直到你停止。',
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
	messages: '收到的消息',
	receivedOf: '已接收',
	eta: '还需约 {t}',
	rateNow: '速率',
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
