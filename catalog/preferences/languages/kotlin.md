---
title: Kotlin
summary: Compose with Material 3, JDK 21 for Gradle, no daemon left behind
load: on-demand
when: writing, changing or building Kotlin or Java code for Android
paths: "*.kt, *.kts, *.gradle, libs.versions.toml, AndroidManifest.xml"
commands: gradlew, gradle
order: 40
---
# Kotlin

- Compose with Material 3, Gradle in the Kotlin DSL, versions in `gradle/libs.versions.toml`. Gradle runs on JDK 21.
- Coroutines belong to a scope that ends with the screen or the service. Slow work is never on the main thread.
- No `!!` on what comes from the system, a file or the network.
- Look up from which Android version a call exists, and what older versions get instead.
- `org.gradle.jvmargs=-Xmx4g` at most. After the work `./gradlew --stop`.
