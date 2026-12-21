// 前景/背景の比較用。利用者のファイル・設定・クリップボードは扱わない。
import AppKit
final class Cover: NSObject, NSApplicationDelegate {
    var window: NSWindow!
    func applicationDidFinishLaunching(_ notification: Notification) {
        window = NSWindow(contentRect: NSRect(x:80,y:80,width:620,height:240),styleMask:[.titled,.closable,.miniaturizable,.resizable],backing:.buffered,defer:false)
        window.title = "SoraEPUB 背景条件用ウインドウ"
        let label=NSTextField(labelWithString:"測定用の無内容ウインドウです。ファイルの読込・保存はしません。")
        label.frame=NSRect(x:20,y:160,width:580,height:40);window.contentView!.addSubview(label)
        for (title,selector,x) in [("画面を覆う",#selector(cover),20.0),("小さくする",#selector(small),200.0),("終了",#selector(quit),380.0)] {
            let button=NSButton(title:title,target:self,action:selector);button.frame=NSRect(x:x,y:80,width:160,height:40);window.contentView!.addSubview(button)
        }
        window.orderFront(nil)
    }
    @objc func cover(){if let screen=window.screen ?? NSScreen.main {window.setFrame(screen.visibleFrame,display:true)}}
    @objc func small(){window.setFrame(NSRect(x:80,y:80,width:620,height:240),display:true)}
    @objc func quit(){NSApp.terminate(nil)}
    func applicationShouldTerminateAfterLastWindowClosed(_ sender:NSApplication)->Bool{return true}
}
let app=NSApplication.shared;let delegate=Cover();app.setActivationPolicy(.regular);app.delegate=delegate;app.run()
