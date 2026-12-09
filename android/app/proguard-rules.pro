# The protocol library declares its JNI/reflection boundary in consumer-rules.pro.
# Application code is optimized and obfuscated without blanket retention rules.
# JNA builds the structures of the native calls by reflection from its own package, and some of those classes and constructors are not public: R8 may widen
# their access so that the optimized code reaches them as the code it was written for does. A global option, so it is here and not in the consumer rules.
-allowaccessmodification
