# JNI locates these entry points and JNA reflects over Structure fields and callbacks.
-keep,allowoptimization class com.sun.jna.Native { *; }
-keep,allowoptimization class com.sun.jna.CallbackReference { *; }
-keepclassmembers class * extends com.sun.jna.Structure {
    public <fields>;
    public <init>(...);
}
-keepclassmembers class * implements com.sun.jna.Callback { public <methods>; }
-keepclassmembers interface * extends com.sun.jna.Callback { public <methods>; }
-keepclasseswithmembernames,includedescriptorclasses class * { native <methods>; }
-keepattributes RuntimeVisibleAnnotations

# Desktop AWT integrations are absent on Android and are never called by the facade.
-dontwarn java.awt.Component
-dontwarn java.awt.GraphicsEnvironment
-dontwarn java.awt.HeadlessException
-dontwarn java.awt.Window
