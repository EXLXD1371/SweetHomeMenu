import UIKit
import WebKit
import UniformTypeIdentifiers
import MenuCore

// All database work, including the first catalog import, runs off the UI thread.
private actor MenuStore {
    func call(_ request: String, file: URL? = nil) throws -> String {
        let root = try FileManager.default.url(for: .applicationSupportDirectory,
            in: .userDomainMask, appropriateFor: nil, create: true)
        let images = Bundle.main.bundleURL.appendingPathComponent("images")
        let response = shm_call(root.path, images.path, request, file?.path ?? "")
        defer { shm_free(response) }
        return String(cString: response)
    }
}

private typealias Reply = (Any?, String?) -> Void

// WKUserContentController retains its message handlers.
private final class MenuHandler: NSObject, WKScriptMessageHandlerWithReply {
    weak var owner: MenuController?

    @MainActor func userContentController(_ userContentController: WKUserContentController,
        didReceive message: WKScriptMessage, replyHandler: @escaping Reply) {
        guard let owner, message.frameInfo.isMainFrame,
              owner.isLocalPage(message.frameInfo.request.url),
              let body = message.body as? String else {
            replyHandler(nil, "仅允许本地菜单页面访问数据")
            return
        }
        owner.handle(body, reply: replyHandler)
    }
}

final class MenuController: UIViewController, WKNavigationDelegate, UIDocumentPickerDelegate {
    private let store = MenuStore()
    private let page = Bundle.main.bundleURL.appendingPathComponent("Web/index.html")
    private var pickerCompletion: ((URL?) -> Void)?
    private var choosingFile = false

    override func viewDidLoad() {
        super.viewDidLoad()
        let config = WKWebViewConfiguration()
        let handler = MenuHandler()
        handler.owner = self
        config.userContentController.addScriptMessageHandler(handler, contentWorld: .page, name: "sweetHome")
        let web = WKWebView(frame: .zero, configuration: config)
        web.navigationDelegate = self
        web.scrollView.contentInsetAdjustmentBehavior = .never
        view.backgroundColor = UIColor(red: 0.97, green: 0.97, blue: 0.95, alpha: 1)
        web.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(web)
        let safe = view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            web.topAnchor.constraint(equalTo: safe.topAnchor),
            web.bottomAnchor.constraint(equalTo: safe.bottomAnchor),
            web.leadingAnchor.constraint(equalTo: safe.leadingAnchor),
            web.trailingAnchor.constraint(equalTo: safe.trailingAnchor)
        ])
        web.loadFileURL(page, allowingReadAccessTo: page.deletingLastPathComponent())
    }

    func isLocalPage(_ url: URL?) -> Bool {
        guard let url, url.isFileURL else { return false }
        // Page navigation uses hash fragments. Never allow another document.
        return url.resolvingSymlinksInPath().path == page.resolvingSymlinksInPath().path
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        decisionHandler(action.targetFrame?.isMainFrame == true && isLocalPage(action.request.url) ? .allow : .cancel)
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        webView.loadFileURL(page, allowingReadAccessTo: page.deletingLastPathComponent())
    }

    fileprivate func handle(_ body: String, reply: @escaping Reply) {
        guard let object = try? JSONSerialization.jsonObject(with: Data(body.utf8)) as? [String: Any],
              let command = object["command"] as? String,
              let args = object["args"] as? [String: Any] else {
            reply(nil, "无效请求")
            return
        }
        Task {
            do {
                switch command {
                case "menu_request", "restore_backup":
                    reply(try await store.call(body), nil)
                case "copy_text":
                    guard let text = args["text"] as? String else {
                        reply(nil, "复制内容无效")
                        return
                    }
                    UIPasteboard.general.string = text
                    reply(#"{"data":null}"#, nil)
                case "export_backup", "export_meal_records", "inspect_backup":
                    guard !choosingFile, presentedViewController == nil else {
                        reply(nil, "请先完成当前文件操作")
                        return
                    }
                    choosingFile = true
                    defer { choosingFile = false }
                    if command == "inspect_backup" {
                        reply(try await inspect(body), nil)
                    } else {
                        let name: String
                        if command == "export_backup" {
                            name = "家的菜单.shmenu"
                        } else {
                            let formats = ["txt":"txt", "markdown":"md", "csv":"csv", "xlsx":"xlsx"]
                            guard let format = args["format"] as? String, let ext = formats[format] else {
                                reply(nil, "导出格式无效")
                                return
                            }
                            guard let start = args["start"] as? String, let end = args["end"] as? String,
                                  [start, end].allSatisfy({ $0.range(of: #"^\d{4}-\d{2}-\d{2}$"#, options: .regularExpression) != nil }) else {
                                reply(nil, "日期格式无效")
                                return
                            }
                            name = "用餐记录_\(start)_\(end).\(ext)"
                        }
                        reply(try await export(body, name: name), nil)
                    }
                default:
                    reply(nil, "不支持的操作")
                }
            } catch {
                reply(nil, "文件或数据操作失败，请检查存储空间和文件权限")
            }
        }
    }

    private func inspect(_ body: String) async throws -> String {
        _ = try await store.call(#"{"command":"clear_preview","args":{}}"#)
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.data], asCopy: true)
        guard let file = await choose(picker) else { return #"{"data":null}"# }
        // The picker supplies a temporary copy. The user's original is never modified.
        guard file.pathExtension.lowercased() == "shmenu" else {
            return #"{"error":{"code":"validation","message":"请选择 .shmenu 备份文件"}}"#
        }
        return try await store.call(body, file: file)
    }

    private func export(_ body: String, name: String) async throws -> String {
        let temp = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: temp, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: temp) }
        let file = temp.appendingPathComponent(name)
        let result = try await store.call(body, file: file)
        guard FileManager.default.fileExists(atPath: file.path) else { return result }
        let picker = UIDocumentPickerViewController(forExporting: [file], asCopy: true)
        guard let url = await choose(picker) else { return #"{"data":null}"# }
        let json = try JSONSerialization.data(withJSONObject: ["data":url.lastPathComponent])
        return String(decoding: json, as: UTF8.self)
    }

    private func choose(_ picker: UIDocumentPickerViewController) async -> URL? {
        await withCheckedContinuation { continuation in
            pickerCompletion = { continuation.resume(returning: $0) }
            picker.delegate = self
            picker.modalPresentationStyle = .fullScreen
            present(picker, animated: true)
        }
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        let completion = pickerCompletion
        pickerCompletion = nil
        completion?(urls.first)
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        documentPicker(controller, didPickDocumentsAt: [])
    }
}
