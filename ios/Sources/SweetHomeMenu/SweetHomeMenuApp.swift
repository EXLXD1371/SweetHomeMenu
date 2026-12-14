import SwiftUI

@main
struct SweetHomeMenuApp: App {
    var body: some Scene {
        WindowGroup {
            MenuScreen().preferredColorScheme(.light)
        }
    }
}

struct MenuScreen: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> MenuController { MenuController() }
    func updateUIViewController(_ controller: MenuController, context: Context) {}
}
