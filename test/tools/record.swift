// Record the default (or named) microphone to a 32-bit float WAV, without dropping buffers.
// swiftc -O record.swift -o ../out/record && ../out/record out.wav seconds [device-name-substring]
import AVFoundation
import CoreAudio

let args = CommandLine.arguments
guard args.count >= 3, let secs = Double(args[2]) else { print("usage: record out.wav seconds [device]"); exit(2) }
let out = URL(fileURLWithPath: args[1])

func inputDevice(named sub: String) -> AudioDeviceID? {
  var addr = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyDevices, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
  var size: UInt32 = 0
  AudioObjectGetPropertyDataSize(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size)
  var ids = [AudioDeviceID](repeating: 0, count: Int(size) / MemoryLayout<AudioDeviceID>.size)
  AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size, &ids)
  for id in ids {
    var naddr = AudioObjectPropertyAddress(mSelector: kAudioObjectPropertyName, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
    var name: Unmanaged<CFString>? = nil
    var nsize = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
    AudioObjectGetPropertyData(id, &naddr, 0, nil, &nsize, &name)
    if let n = name?.takeRetainedValue() as String?, n.contains(sub) { return id }
  }
  return nil
}

let engine = AVAudioEngine()
if args.count >= 4, var dev = inputDevice(named: args[3]) {
  let unit = engine.inputNode.audioUnit!
  AudioUnitSetProperty(unit, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &dev, UInt32(MemoryLayout<AudioDeviceID>.size))
}
let input = engine.inputNode
let fmt = input.outputFormat(forBus: 0)
let mono = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: fmt.sampleRate, channels: 1, interleaved: false)!
var file: AVAudioFile? = try! AVAudioFile(forWriting: out, settings: mono.settings, commonFormat: .pcmFormatFloat32, interleaved: false)
var frames: AVAudioFramePosition = 0
let want = AVAudioFramePosition(secs * fmt.sampleRate)
let done = DispatchSemaphore(value: 0)
input.installTap(onBus: 0, bufferSize: 4096, format: fmt) { buf, _ in
  let n = Int(buf.frameLength)
  let m = AVAudioPCMBuffer(pcmFormat: mono, frameCapacity: AVAudioFrameCount(n))!
  m.frameLength = AVAudioFrameCount(n)
  let src = buf.floatChannelData![0]
  let dst = m.floatChannelData![0]
  for i in 0..<n { dst[i] = src[i] }
  try? file?.write(from: m)
  frames += AVAudioFramePosition(n)
  if frames >= want { done.signal() }
}
try! engine.start()
FileHandle.standardError.write("recording at \(fmt.sampleRate) Hz, \(fmt.channelCount) ch\n".data(using: .utf8)!)
done.wait()
engine.stop()
input.removeTap(onBus: 0)
file = nil // closes the file
