// Privacy and terms for the website and distributed apps. Keep the data disclosures aligned
// with app.html, browser storage, permissions and store reports; never promise absolute immunity.
import type { Lang } from './i18n';

export const UPDATED = '2026-12-11';
export const COMPANY = 'MONDAY LABS LTD';
export const CONTACT = 'hello@mondaylabs.ltd';
const LICENSE = 'https://github.com/mondaylabsltd/sonocode/blob/main/LICENSE';
const CLOUDFLARE = 'https://www.cloudflare.com/privacypolicy/';
const ICO = 'https://ico.org.uk/make-a-complaint/';

export interface LegalDoc {
	title: string;
	description: string;
	summary?: string[];
	sections: { h: string; p?: string[]; list?: string[] }[];
}
export interface Legal {
	updated: string;
	summaryTitle: string;
	home: string;
	privacy: LegalDoc;
	terms: LegalDoc;
}

const en: Legal = {
	updated: 'Last updated: ',
	summaryTitle: 'Key points',
	home: 'Home',
	privacy: {
		title: 'Privacy Policy',
		description:
			'Files and microphone sound are processed locally in your browser. What the website and support email handle.',
		sections: [
			{
				h: 'Files and sound stay on your devices',
				p: [
					`${COMPANY} provides SonoCode at sonocode.link and its iPhone, Android and desktop apps. Files, text and microphone sound are processed on your device (in the browser or in the app) and are never uploaded to our servers. We do not record the microphone, keep audio, or provide cloud storage or file recovery.`,
					'The microphone is used only while the Receive screen is listening, and only after you allow it. The speaker plays the data you choose to send. Received files are saved where you choose. The apps make no network connections and contain no analytics or advertising.'
				]
			},
			{
				h: 'Website records',
				p: [
					`Cloudflare processes IP addresses and request details to deliver and protect the website. See [Cloudflare’s privacy policy](${CLOUDFLARE}).`,
					'The website stores your settings (speed, volume, language) in browser local storage. It uses no analytics, cookies or advertising, and does not record your microphone, typed text or transferred files.'
				]
			},
			{
				h: 'Email',
				p: ['If you email us, we use your address and message to handle the conversation.']
			},
			{
				h: 'Purpose and retention',
				p: [
					'We use these records for operating and securing the website and responding to enquiries, based on our legitimate interests. We do not sell personal data or use it for advertising. We keep records only as needed for those purposes, legal obligations or an unresolved dispute, then delete or anonymise them.',
					'Hosting and email providers process relevant records for these purposes. Processing may occur outside your country; applicable transfer safeguards are required where the law requires them.'
				]
			},
			{
				h: 'Contact and choices',
				p: [
					`You can clear local website data and revoke microphone access in your browser or device settings. For applicable data-access, correction, deletion, restriction, objection or portability requests, email [${CONTACT}](mailto:${CONTACT}). You may also contact your local data-protection authority, including the [UK ICO](${ICO}). Policy changes are dated on this page.`
				]
			}
		]
	},
	terms: {
		title: 'Terms of Service',
		description:
			'A local file-transfer tool: your responsibilities, usage risks and limits on warranties and liability.',
		sections: [
			{
				h: 'About the tool',
				p: [
					`${COMPANY} provides the SonoCode website and apps. They transfer files from one device’s speaker to another device’s microphone. By using it you accept these terms; if you do not agree, stop using it. The source code is available under the [MIT License](${LICENSE}); these terms do not change that licence.`
				]
			},
			{
				h: 'Your responsibilities',
				p: [
					'Only send content you are authorised to share. You are responsible for its legality, the devices and recipients you choose, keeping backups and checking received files before opening or deleting originals. Do not distribute malware, infringe others’ rights or attack the website. We do not receive or supervise transfers and cannot restore lost files.',
					'Do not rely on this tool as the only backup, or for a safety-critical operation where a failed or delayed transfer could cause injury or serious loss.'
				]
			},
			{
				h: 'Transfer and sound risks',
				p: [
					'Transfers are not encrypted or authenticated. Anyone who can hear or record the sound may decode its content. Encrypt sensitive files first, and verify the sender independently.',
					'Sending plays a continuous sound. Keep the volume at a comfortable level, do not hold a speaker against your ear, and consider people and animals nearby.'
				]
			},
			{
				h: 'Maintenance',
				p: [
					'The website is free. We may change or stop it at any time. Using it does not include custom development, a support response deadline, future features or perpetual updates.'
				]
			},
			{
				h: 'Warranties and liability',
				p: [
					'Except for guarantees required by applicable law, the tool is provided “as is” and “as available”. We do not promise uninterrupted or error-free operation, a particular speed, compatibility with every device or fitness for a particular purpose.',
					'To the extent permitted by law, we are not responsible for losses caused by device faults, third-party services or misuse that we did not cause. We exclude liability for loss of business profits, business interruption and goodwill from commercial use. Developers and contributors do not assume additional obligations merely by making the source available.',
					'These limits do not exclude fraud, death or personal injury caused by our negligence, or any responsibility or protection that applicable law does not allow us to exclude.'
				]
			},
			{
				h: 'Updates and contact',
				p: [
					`Updates to these terms are dated here and apply to subsequent use. Contact [${CONTACT}](mailto:${CONTACT}) with questions.`
				]
			}
		]
	}
};

const zh: Legal = {
	updated: '最后更新：',
	summaryTitle: '要点',
	home: '首页',
	privacy: {
		title: '隐私政策',
		description: '文件和麦克风声音在浏览器本地处理；简要说明网站及联系邮件会处理哪些信息。',
		sections: [
			{
				h: '文件和声音留在你的设备上',
				p: [
					`${COMPANY} 提供 sonocode.link 上的 SonoCode 及其 iPhone、Android 和桌面应用。文件、文字和麦克风声音在你的设备上（浏览器或应用中）处理，不会上传到我们的服务器。我们不录音、不保存音频，也不提供云存储或文件恢复。`,
					'麦克风只在“接收”界面收听时、并在你允许之后使用。扬声器播放你选择发送的数据。收到的文件保存在你选择的位置。应用不联网，不含统计或广告。'
				]
			},
			{
				h: '网站记录',
				p: [
					`Cloudflare 为提供和保护网站处理 IP 地址和请求信息，详见 [Cloudflare 隐私政策](${CLOUDFLARE})。`,
					'网站在浏览器本地存储中保存你的设置（速度、音量、语言）。不使用统计、Cookie 或广告，也不记录你的麦克风、输入的文字或传输的文件。'
				]
			},
			{
				h: '电子邮件',
				p: ['如果你给我们发邮件，我们会使用你的地址和邮件内容来处理沟通。']
			},
			{
				h: '目的和保存期限',
				p: [
					'我们基于正当利益，将上述记录用于运营和保护网站以及回复咨询。我们不出售个人数据，也不将其用于广告。记录只在上述目的、法律义务或未解决争议所需期间保存，之后删除或匿名化。',
					'托管和邮件服务商为这些目的处理相关记录。处理可能发生在你所在国家之外；在法律要求时，需采取适用的跨境传输保障措施。'
				]
			},
			{
				h: '联系与选择',
				p: [
					`你可在浏览器或系统设置中清除本地网站数据、撤销麦克风权限。如需依法访问、更正、删除、限制处理、反对处理或迁移个人数据，请联系 [${CONTACT}](mailto:${CONTACT})；也可向所在地数据保护机构（包括[英国 ICO](${ICO})）反映问题。政策更新以本页日期为准。`
				]
			}
		]
	},
	terms: {
		title: '服务条款',
		description: '本地文件传输工具：你的责任、使用风险，以及担保和责任的限制。',
		sections: [
			{
				h: '关于本工具',
				p: [
					`${COMPANY} 提供 SonoCode 网站和应用，用一台设备的扬声器和另一台设备的麦克风传文件。继续使用表示接受本条款；如不同意，请停止使用。源代码按 [MIT 许可证](${LICENSE}) 开放，本条款不改变该许可证。`
				]
			},
			{
				h: '你的责任',
				p: [
					'只发送你有权分享的内容。你对内容的合法性、所选设备和接收者、备份，以及在打开收到的文件或删除原件前进行检查负责。不得传播恶意软件、侵犯他人权利或攻击网站。我们不接收也不监督传输，无法恢复丢失的文件。',
					'不要把本工具作为唯一的备份手段，也不要用于传输失败或延迟可能导致人身伤害或重大损失的关键操作。'
				]
			},
			{
				h: '传输与声音风险',
				p: [
					'传输未加密、未认证。能听到或录下声音的人都可能解码其内容。敏感文件请先加密，并通过其他方式确认发送者。',
					'发送时会持续播放声音。请把音量保持在舒适的水平，不要把扬声器贴近耳朵，并留意附近的人和动物。'
				]
			},
			{
				h: '维护',
				p: [
					'网站免费使用。我们可能随时更改或停止网站。使用本网站不包括定制开发、支持响应时限、未来功能或永久更新。'
				]
			},
			{
				h: '担保与责任',
				p: [
					'除适用法律要求的保证外，本工具按“现状”和“可用”提供。我们不承诺不中断或无错误运行、特定速度、兼容所有设备或适合特定用途。',
					'在法律允许的范围内，对于非因我们造成的设备故障、第三方服务或误用导致的损失，我们不承担责任。对于商业使用造成的营业利润、业务中断和商誉损失，我们不承担责任。开发者和贡献者不会仅因公开源代码而承担额外义务。',
					'上述限制不排除欺诈、因我们的过失造成的死亡或人身伤害，以及适用法律不允许排除的任何责任或保护。'
				]
			},
			{
				h: '更新与联系',
				p: [
					`条款更新以本页日期为准，适用于后续使用。如有问题，请联系 [${CONTACT}](mailto:${CONTACT})。`
				]
			}
		]
	}
};

export const LEGAL: Record<Lang, Legal> = { en, zh };

/** Text with **bold** and [links](url), cut into parts for rendering. */
export function inline(text: string): { text: string; href?: string; bold?: boolean }[] {
	const out: { text: string; href?: string; bold?: boolean }[] = [];
	const re = /\*\*([^*]+)\*\*|\[([^\]]+)\]\(([^)]+)\)/g;
	let last = 0;
	for (const m of text.matchAll(re)) {
		if (m.index! > last) out.push({ text: text.slice(last, m.index) });
		out.push(m[1] ? { text: m[1], bold: true } : { text: m[2], href: m[3] });
		last = m.index! + m[0].length;
	}
	if (last < text.length) out.push({ text: text.slice(last) });
	return out;
}
