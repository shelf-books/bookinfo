// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    kotlin("jvm") version "2.5.0"
    kotlin("plugin.serialization") version "2.5.0"
    id("com.vanniktech.maven.publish") version "0.37.0"
}

group = "bid.shlf"
version = "2.0.0"

repositories {
    mavenCentral()
}

dependencies {
    api("com.squareup.okhttp3:okhttp:5.5.1")
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")
    testImplementation(kotlin("test"))
}

// Kotlin's publishing checks bring 1.84, which has known vulnerabilities.
configurations.configureEach {
    resolutionStrategy.eachDependency {
        if (requested.group == "org.bouncycastle") useVersion("1.87")
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_11
        allWarningsAsErrors = true
        freeCompilerArgs.add("-Xjdk-release=11")
    }
}

java {
    targetCompatibility = JavaVersion.VERSION_11
}

tasks.test {
    useJUnitPlatform()
}

mavenPublishing {
    publishToMavenCentral(automaticRelease = true)
    signAllPublications()

    pom {
        name = "bookinfo"
        description = "Look up books, authors, series and ISBNs. Free, no API key."
        url = "https://github.com/shelf-books/bookinfo"
        licenses {
            license {
                name = "MIT"
                url = "https://opensource.org/license/mit"
            }
        }
        developers {
            developer {
                id = "tn3w"
                name = "tn3w"
                url = "https://github.com/tn3w"
            }
        }
        scm {
            url = "https://github.com/shelf-books/bookinfo"
            connection = "scm:git:https://github.com/shelf-books/bookinfo.git"
        }
    }
}
