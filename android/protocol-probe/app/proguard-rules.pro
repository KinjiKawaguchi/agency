# JNA resolves native methods and Structure fields by their names.
-keep class com.sun.jna.** { *; }
-keep class uniffi.agency_client_protocol.** { *; }

# JNA's optional desktop AWT entry points are never called by this Android probe.
-dontwarn java.awt.Component
-dontwarn java.awt.GraphicsEnvironment
-dontwarn java.awt.HeadlessException
-dontwarn java.awt.Window
