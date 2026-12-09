# JNA 5.19.1 native/dispatch.c initIDs and native/callback.c resolve these names and descriptors.
# Keep the JNI boundary, not the JNA package. The probe tests the optimized APK on Android.
-keep,includedescriptorclasses class com.sun.jna.Native { *; }
-keep,includedescriptorclasses class com.sun.jna.CallbackReference { *; }
-keep class com.sun.jna.Pointer {
    <init>(long);
    long peer;
}
-keep class com.sun.jna.Structure {
    com.sun.jna.Pointer memory;
    long typeInfo;
    com.sun.jna.Pointer getTypeInfo();
    static com.sun.jna.Structure newInstance(java.lang.Class, long);
    void autoRead();
    void autoWrite();
}
-keep interface com.sun.jna.Structure$ByValue
-keep interface com.sun.jna.Callback
-keep class com.sun.jna.CallbackReference$AttachOptions
-keep class com.sun.jna.WString { <init>(java.lang.String); }
-keep interface com.sun.jna.NativeMapped { java.lang.Object toNative(); }
-keep class com.sun.jna.IntegerType { long value; }
-keep class com.sun.jna.PointerType { com.sun.jna.Pointer pointer; }
-keep class com.sun.jna.JNIEnv
-keep interface com.sun.jna.Native$ffi_callback { void invoke(long, long, long); }
-keep interface com.sun.jna.FromNativeConverter { java.lang.Class nativeType(); }
-keep interface com.sun.jna.Callback$UncaughtExceptionHandler {
    void uncaughtException(com.sun.jna.Callback, java.lang.Throwable);
}
-keep class com.sun.jna.Structure$FFIType$FFITypes {
    static com.sun.jna.Pointer ffi_type_*;
}

# Klass.newInstance creates JNA's own structure types (the non-public Structure$FFIType among them) reflectively: it has to stay in JNA's package, as the access check
# of a non-public class is made against the caller's package.
-keep class com.sun.jna.Klass { *; }

# UniFFI 0.33 registers its external methods by name with JNA Native.register.
-keepclasseswithmembers,includedescriptorclasses class uniffi.agency_client_protocol.* { native <methods>; }
# NativeMappedConverter instantiates mapped field types through their no-argument constructor.
-keepclassmembers class * implements com.sun.jna.NativeMapped { public <init>(); }
# Structure walks the class hierarchy to read FieldOrder. Full-mode R8 needs both
# the annotation type and annotated classes kept, not only their field members.
-keep @interface com.sun.jna.Structure$FieldOrder { *; }
-keep class * extends com.sun.jna.Structure {
    public <fields>;
    public <init>(...);
}
# Callback methods are read reflectively.
-keepclassmembers class * implements com.sun.jna.Callback { public <methods>; }
-keepclassmembers interface * extends com.sun.jna.Callback { public <methods>; }
-keepclasseswithmembernames,includedescriptorclasses class * { native <methods>; }
-keepattributes RuntimeVisibleAnnotations

# Desktop AWT integrations are absent on Android and are never called by the facade.
-dontwarn java.awt.Component
-dontwarn java.awt.GraphicsEnvironment
-dontwarn java.awt.HeadlessException
-dontwarn java.awt.Window
