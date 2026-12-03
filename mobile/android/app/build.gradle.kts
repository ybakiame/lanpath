import groovy.json.JsonSlurper
import java.io.File
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
  id("com.android.application")
  id("org.jetbrains.kotlin.android")
}

val repoRoot = rootDir.parentFile.parentFile
val productVersion = File(repoRoot, "mobile/VERSION").readText().trim()

fun resolveNshJavaDir(): File {
  val override = System.getenv("NSH_ANDROID_JAVA_DIR")
  if (!override.isNullOrBlank()) {
    return File(override)
  }
  val cargoLock = File(repoRoot, "apps/mobile/Cargo.toml")
  val process = ProcessBuilder(
    "cargo", "metadata", "--format-version", "1",
    "--filter-platform", "aarch64-linux-android",
    "--manifest-path", cargoLock.absolutePath
  ).redirectErrorStream(false).start()
  val output = process.inputStream.bufferedReader().readText()
  val exit = process.waitFor()
  if (exit == 0) {
    @Suppress("UNCHECKED_CAST")
    val meta = JsonSlurper().parseText(output) as Map<String, Any>
    @Suppress("UNCHECKED_CAST")
    val packages = meta["packages"] as List<Map<String, Any>>
    val pkg = packages.firstOrNull { it["name"] == "nsh-platform-android" }
    val manifest = pkg?.get("manifest_path") as? String
    if (manifest != null) {
      val javaDir = File(File(manifest).parentFile, "java")
      if (javaDir.isDirectory) return javaDir
    }
  }
  throw GradleException("无法定位 nsh-platform-android 的 java 源码目录；请先运行 cargo fetch --manifest-path apps/mobile/Cargo.toml")
}

val nshJavaDir = resolveNshJavaDir()

android {
  namespace = "com.ybakiame.lanpath.app"
  compileSdk = 36

  defaultConfig {
    applicationId = "com.ybakiame.lanpath"
    minSdk = 33
    targetSdk = 36
    versionCode = 1
    versionName = productVersion
    ndk { abiFilters += "arm64-v8a" }
  }

  sourceSets {
    getByName("main") {
      java.srcDir(nshJavaDir)
    }
  }

  buildTypes {
    release {
      isMinifyEnabled = false
    }
  }

  compileOptions {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
  }

  packaging {
    jniLibs {
      useLegacyPackaging = false
    }
  }
}

kotlin {
  compilerOptions {
    jvmTarget = JvmTarget.JVM_17
  }
}

dependencies {
  implementation(project(":vpn"))
  implementation(files("../vpn/libs/lanpathcore.aar"))
  implementation("androidx.core:core-ktx:1.13.1")
}
