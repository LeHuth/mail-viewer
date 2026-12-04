<?php
// Renders one Yii 1 mail view outside the application.
//
// Reads a JSON render request on stdin and writes one JSON object to stdout:
// {"html": "...", "warnings": [...], "error": {...} | null}.
// Yii, CHtml, ThemeStyle, the models, and every other application class are
// replaced by stubs that read from the request, so no application code or
// configuration is loaded.

declare(strict_types=1);

final class Harness
{
    /**
     * A fix names the value that would make the issue go away: where to add it (the fixture
     * or the settings), its JSON path there, and a default value.
     *
     * @var array<string, array{level: string, message: string, file: ?string, line: ?int, count: int, fix: ?array}>
     */
    private static array $warnings = [];
    private static ?array $error = null;
    private static string $templatesDir = '';
    /** @var array<string, string> real file → draft file */
    private static array $overrides = [];
    /** @var array<string, true> real files whose drafts were included */
    private static array $usedDrafts = [];

    /** Assoc-array view of the request: theme, constants, params, classConstants, staticMethods. */
    public static array $config = [];
    /** Object view of the request: variables and models keep the object/array distinction of the JSON. */
    public static ?object $data = null;
    /** `$this` of the template, also used by stub objects that render view files. */
    public static ?ViewContext $view = null;

    public static function boot(string $raw): void
    {
        self::$config = json_decode($raw, true, 512, JSON_THROW_ON_ERROR);
        self::$data = json_decode($raw, false, 512, JSON_THROW_ON_ERROR);
        self::$templatesDir = rtrim((string) self::$config['templatesDir'], '/') . '/';
        self::$overrides = array_filter((array) (self::$config['overrides'] ?? []), 'is_string');
    }

    /** The file to include for `$file`: its draft if there is one. */
    public static function source(string $file): string
    {
        $real = realpath($file) ?: $file;
        if (isset(self::$overrides[$real])) {
            self::$usedDrafts[$real] = true;
            return self::$overrides[$real];
        }
        return $file;
    }

    /** The real file a draft file stands for, so warnings and partial lookups use real paths. */
    public static function realPath(string $file): string
    {
        $real = array_search($file, self::$overrides, true);
        return $real === false ? $file : $real;
    }

    public static function warn(string $message, ?array $fix = null): void
    {
        [$file, $line] = self::callerInTemplates();
        self::record('stub', $message, $file, $line, $fix);
    }

    /** @return array{target: string, path: list<string|int>, value: mixed} */
    public static function fix(string $target, array $path, mixed $value): array
    {
        return compact('target', 'path', 'value');
    }

    public static function record(string $level, string $message, ?string $file, ?int $line, ?array $fix = null): void
    {
        $file = $file === null ? null : self::relative(self::realPath($file));
        $key = "$level|$message|$file|$line";
        if (isset(self::$warnings[$key])) {
            self::$warnings[$key]['count']++;
            return;
        }
        self::$warnings[$key] = compact('level', 'message', 'file', 'line', 'fix') + ['count' => 1];
    }

    public static function fail(string $message, ?string $file, ?int $line, ?array $fix = null): void
    {
        self::$error = [
            'level' => 'error',
            'message' => $message,
            'file' => $file === null ? null : self::relative(self::realPath($file)),
            'line' => $line,
            'count' => 1,
            'fix' => $fix,
        ];
    }

    /** The innermost stack frame that lies in a template, so warnings point at the line that caused them. */
    private static function callerInTemplates(): array
    {
        foreach (debug_backtrace(DEBUG_BACKTRACE_IGNORE_ARGS) as $frame) {
            $file = $frame['file'] ?? '';
            if ($file !== __FILE__ && $file !== '') {
                return [$file, $frame['line'] ?? null];
            }
        }
        return [null, null];
    }

    private static function relative(string $file): string
    {
        return str_starts_with($file, self::$templatesDir) ? substr($file, strlen(self::$templatesDir)) : basename($file);
    }

    /** Writes the response. Runs as a shutdown function, so it also reports fatal errors. */
    public static function finish(): void
    {
        $last = error_get_last();
        if ($last !== null && in_array($last['type'], [E_ERROR, E_PARSE, E_CORE_ERROR, E_COMPILE_ERROR], true) && self::$error === null) {
            self::fail($last['message'], $last['file'], $last['line']);
        }
        $html = '';
        while (ob_get_level() > 0) {
            $html = ob_get_clean() . $html;
        }
        fwrite(STDOUT, json_encode(
            [
                'html' => $html,
                'warnings' => array_values(self::$warnings),
                'error' => self::$error,
                'usedDrafts' => array_keys(self::$usedDrafts),
            ],
            JSON_INVALID_UTF8_SUBSTITUTE | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE,
        ));
    }

    /**
     * JSON objects become Fixture objects, JSON arrays stay PHP arrays.
     *
     * @param list<string|int> $path where the value sits in the fixture, such as ["variables", "items", 0]
     */
    public static function wrap(mixed $value, array $path): mixed
    {
        if ($value instanceof stdClass) {
            $fields = [];
            foreach (get_object_vars($value) as $key => $field) {
                $fields[$key] = self::wrap($field, [...$path, $key]);
            }
            return new Fixture($fields, $path);
        }
        if (is_array($value)) {
            return array_map(fn ($item, $index) => self::wrap($item, [...$path, $index]), $value, array_keys($value));
        }
        return $value;
    }

    /**
     * The folders of a Yii path alias root, in lookup order: `aliases` from the settings (one
     * folder, or a list such as an overwrite folder before the base), else Yii's default layout,
     * where `application` is the `protected` folder and `webroot` the folder above it.
     *
     * @return list<string>
     */
    public static function aliasFolders(string $root): array
    {
        $configured = self::$config['aliases'][$root] ?? null;
        if ($configured !== null) {
            $folders = array_filter((array) $configured, 'is_string');
            return array_values(array_map(fn (string $folder) => rtrim($folder, '/'), $folders));
        }
        $protected = self::protectedDir();
        return match ($root) {
            'application' => $protected === null ? [] : [$protected],
            'webroot' => $protected === null ? [] : [dirname($protected)],
            default => [],
        };
    }

    /**
     * Looks for a file that `getPathOfAlias` placed in the first folder of an alias in the
     * alias's other folders, so a base checkout fills in what an overwrite folder lacks.
     *
     * @return list<string> the candidate paths, the given one first
     */
    public static function aliasCandidates(string $file): array
    {
        $roots = array_unique(['application', 'webroot', ...array_keys(self::$config['aliases'] ?? [])]);
        foreach ($roots as $root) {
            $folders = self::aliasFolders((string) $root);
            $first = $folders[0] ?? null;
            if ($first !== null && str_starts_with($file, "$first/")) {
                $relative = substr($file, strlen($first));
                return array_map(fn (string $folder) => $folder . $relative, $folders);
            }
        }
        return [$file];
    }

    private static function protectedDir(): ?string
    {
        for ($dir = rtrim(self::$templatesDir, '/'); $dir !== '/' && $dir !== '.' && $dir !== ''; $dir = dirname($dir)) {
            if (basename($dir) === 'protected') {
                return $dir;
            }
        }
        return null;
    }

    public static function templatesDir(): string
    {
        return rtrim(self::$templatesDir, '/');
    }

    /** @return list<Fixture> the fixture records of a model class, from `models` in the fixture or settings. */
    public static function records(string $class): array
    {
        $models = self::$data->models ?? null;
        $records = $models->{$class} ?? null;
        if (!is_array($records)) {
            self::warn("no fixture records for $class", self::fix('fixture', ['models', $class], []));
            return [];
        }
        return self::wrap($records, ['models', $class]);
    }
}

/**
 * Stands in for a model or any other object from the fixture. Properties read
 * the fixture fields; a method call reads a field named like the method
 * ("getTrailerName()" or "getTrailerName"), or the property it gets ("trailerName").
 */
final class Fixture implements ArrayAccess, IteratorAggregate, Countable, JsonSerializable
{
    /** @param list<string|int> $path */
    public function __construct(private array $fields, private array $path)
    {
    }

    public function __get(string $name): mixed
    {
        if (array_key_exists($name, $this->fields)) {
            return $this->fields[$name];
        }
        Harness::warn("fixture has no field \"{$this->label($name)}\"", Harness::fix('fixture', [...$this->path, $name], $name));
        return null;
    }

    public function __isset(string $name): bool
    {
        return isset($this->fields[$name]);
    }

    public function __set(string $name, mixed $value): void
    {
        $this->fields[$name] = $value;
    }

    public function __unset(string $name): void
    {
        unset($this->fields[$name]);
    }

    public function __call(string $name, array $arguments): mixed
    {
        foreach (["$name()", $name] as $key) {
            if (array_key_exists($key, $this->fields)) {
                return $this->fields[$key];
            }
        }
        if (preg_match('/^(?:get|is|has)([A-Z].*)$/', $name, $match) && array_key_exists(lcfirst($match[1]), $this->fields)) {
            return $this->fields[lcfirst($match[1])];
        }
        Harness::warn(
            "fixture has no value for \"{$this->label("$name()")}\"",
            Harness::fix('fixture', [...$this->path, "$name()"], $name),
        );
        return null;
    }

    /** `items[0].title` for the field `title` of the first entry of the variable `items`. */
    private function label(string $field): string
    {
        $segments = $this->path[0] === 'variables' ? array_slice($this->path, 1) : $this->path;
        $label = '';
        foreach ([...$segments, $field] as $segment) {
            $label .= is_int($segment) ? "[$segment]" : ($label === '' ? $segment : ".$segment");
        }
        return $label;
    }

    public function __toString(): string
    {
        return (string) ($this->fields['__toString()'] ?? json_encode($this));
    }

    public function offsetExists(mixed $offset): bool
    {
        return isset($this->fields[$offset]);
    }

    public function offsetGet(mixed $offset): mixed
    {
        return $this->__get((string) $offset);
    }

    public function offsetSet(mixed $offset, mixed $value): void
    {
        $this->fields[$offset] = $value;
    }

    public function offsetUnset(mixed $offset): void
    {
        unset($this->fields[$offset]);
    }

    public function getIterator(): ArrayIterator
    {
        return new ArrayIterator($this->fields);
    }

    public function count(): int
    {
        return count($this->fields);
    }

    public function jsonSerialize(): array
    {
        return $this->fields;
    }
}

/** What `SomeModel::model()` returns: finders that search the fixture records of that class. */
final class StubFinder
{
    public function __construct(private string $class)
    {
    }

    public function findByAttributes(array $attributes, mixed $condition = '', array $params = []): ?Fixture
    {
        return $this->findAllByAttributes($attributes)[0] ?? null;
    }

    public function findAllByAttributes(array $attributes, mixed $condition = '', array $params = []): array
    {
        $this->ignoredCondition($condition);
        return array_values(array_filter(Harness::records($this->class), function (Fixture $record) use ($attributes) {
            foreach ($attributes as $name => $value) {
                $actual = isset($record[$name]) ? $record[$name] : null;
                $matches = is_array($value) ? in_array($actual, $value) : $actual == $value;
                if (!$matches) {
                    return false;
                }
            }
            return true;
        }));
    }

    public function findByPk(mixed $pk, mixed $condition = '', array $params = []): ?Fixture
    {
        return $this->findByAttributes(['id' => $pk], $condition);
    }

    public function findAllByPk(mixed $pks, mixed $condition = '', array $params = []): array
    {
        return $this->findAllByAttributes(['id' => (array) $pks], $condition);
    }

    public function find(mixed $condition = '', array $params = []): ?Fixture
    {
        return $this->findAll($condition)[0] ?? null;
    }

    public function findAll(mixed $condition = '', array $params = []): array
    {
        $this->ignoredCondition($condition);
        return Harness::records($this->class);
    }

    public function count(mixed $condition = '', array $params = []): int
    {
        return count($this->findAll($condition));
    }

    public function exists(mixed $condition = '', array $params = []): bool
    {
        return $this->count($condition) > 0;
    }

    public function __call(string $name, array $arguments): mixed
    {
        Harness::warn("{$this->class}::model()->$name() is not stubbed; it returned null");
        return null;
    }

    private function ignoredCondition(mixed $condition): void
    {
        if ($condition !== '' && $condition !== null && $condition !== []) {
            Harness::warn("{$this->class} finder condition ignored; every fixture record matches it");
        }
    }
}

/** Base of the classes the autoloader invents for every class the templates use. */
abstract class StubClass
{
    public static function model(?string $className = null): StubFinder
    {
        return new StubFinder($className ?? static::class);
    }

    /** Returns `staticMethods[class][method]` from the settings, whatever the arguments. */
    public static function __callStatic(string $name, array $arguments): mixed
    {
        $methods = Harness::$config['staticMethods'][static::class] ?? [];
        if (is_array($methods) && array_key_exists($name, $methods)) {
            return $methods[$name];
        }
        Harness::warn(
            static::class . "::$name() is not stubbed; it returned null",
            Harness::fix('settings', ['staticMethods', static::class, $name], $name)
        );
        return null;
    }

    public function __call(string $name, array $arguments): mixed
    {
        Harness::warn(static::class . "->$name() is not stubbed; it returned null");
        return null;
    }

    public function __get(string $name): mixed
    {
        Harness::warn(static::class . "->$name is not stubbed; it is null");
        return null;
    }

    /** CBaseController::renderInternal, which mail code calls on a controller it creates. */
    public function renderInternal(string $viewFile, mixed $data = null, bool $return = false): ?string
    {
        return Harness::$view->renderViewFile($viewFile, $data, $return);
    }

    public function renderFile(string $viewFile, mixed $data = null, bool $return = false): ?string
    {
        return Harness::$view->renderViewFile($viewFile, $data, $return);
    }
}

// Any class the templates name gets a stub, with the constants from `classConstants` in the settings.
spl_autoload_register(function (string $class): void {
    if (!preg_match('/^[A-Za-z_][A-Za-z0-9_]*$/', $class)) {
        return;
    }
    $constants = '';
    foreach ((Harness::$config['classConstants'][$class] ?? []) as $name => $value) {
        if (preg_match('/^[A-Za-z_][A-Za-z0-9_]*$/', (string) $name)) {
            $constants .= "const $name = " . var_export($value, true) . ";\n";
        }
    }
    eval("final class $class extends StubClass {\n$constants}");
});

final class StubApp
{
    public array $params;
    public string $language;
    public string $baseUrl;

    public function __construct()
    {
        $this->params = Harness::$config['params'] ?: [];
        $this->language = (string) Harness::$config['language'];
        $this->baseUrl = rtrim((string) Harness::$config['baseUrl'], '/');
    }

    public function createUrl(string $route, array $params = [], string $ampersand = '&'): string
    {
        $query = $params ? '?' . http_build_query($params, '', $ampersand) : '';
        return '/' . ltrim($route, '/') . $query;
    }

    public function createAbsoluteUrl(string $route, array $params = [], string $schema = '', string $ampersand = '&'): string
    {
        return $this->baseUrl . $this->createUrl($route, $params, $ampersand);
    }

    public function getBaseUrl(bool $absolute = false): string
    {
        return $this->baseUrl;
    }

    public function __get(string $name): mixed
    {
        Harness::warn("Yii::app()->$name is not stubbed; it is null");
        return null;
    }

    public function __call(string $name, array $arguments): mixed
    {
        Harness::warn("Yii::app()->$name() is not stubbed; it returned null");
        return null;
    }
}

final class Yii
{
    private static ?StubApp $app = null;
    /** @var array<string, array<string, string>> */
    private static array $messages = [];

    public static function app(): StubApp
    {
        return self::$app ??= new StubApp();
    }

    /** Loads nothing: the autoloader stubs every class on first use. Returns the class name, like Yii. */
    public static function import(string $alias, bool $forceInclude = false): string
    {
        $segments = explode('.', $alias);
        return end($segments);
    }

    /** `application.views.mail.footer` becomes `<protected>/views/mail/footer`; false for an unknown root, like Yii. */
    public static function getPathOfAlias(string $alias): string|false
    {
        $segments = explode('.', $alias);
        $root = array_shift($segments);
        $base = Harness::aliasFolders($root)[0] ?? null;
        if ($base === null) {
            Harness::warn(
                "Yii path alias \"$root\" is unknown: set its folder under \"aliases\" in the settings",
                Harness::fix('settings', ['aliases', $root], Harness::templatesDir()),
            );
            return false;
        }
        return implode('/', [$base, ...$segments]);
    }

    /** Logging has no effect on the mail. */
    public static function log(string $message, string $level = 'info', string $category = 'application'): void
    {
    }

    public static function trace(string $message, string $category = 'application'): void
    {
    }

    public static function __callStatic(string $name, array $arguments): mixed
    {
        Harness::warn("Yii::$name() is not stubbed; it returned null");
        return null;
    }

    /** Translates from `<messagesDir>/<language>/<category>.php` when a messages folder is set, like Yii's CPhpMessageSource. */
    public static function t(string $category, string $message, array|int|float $params = [], ?string $source = null, ?string $language = null): string
    {
        $language ??= self::app()->language;
        $translated = self::messages($category, $language)[$message] ?? '';
        $text = $translated !== '' ? $translated : $message;
        if (!is_array($params)) {
            $params = [$params];
        }
        if (isset($params[0]) && str_contains($text, '|')) {
            Harness::warn("Yii::t plural forms are not evaluated: \"$message\"");
        }
        return $params ? strtr($text, array_map('strval', array_filter($params, 'is_scalar'))) : $text;
    }

    private static function messages(string $category, string $language): array
    {
        $key = "$language/$category";
        if (!isset(self::$messages[$key])) {
            $dir = Harness::$config['messagesDir'] ?? null;
            $file = $dir ? "$dir/$language/$category.php" : null;
            self::$messages[$key] = $file && is_file($file) ? (array) (static fn () => include $file)() : [];
        }
        return self::$messages[$key];
    }
}

final class CHtml
{
    public static function encode(mixed $text): string
    {
        return htmlspecialchars((string) $text, ENT_QUOTES, 'UTF-8');
    }

    public static function decode(string $text): string
    {
        return htmlspecialchars_decode($text, ENT_QUOTES);
    }

    public static function tag(string $tag, array $htmlOptions = [], string|false $content = false, bool $closeTag = true): string
    {
        $html = '<' . $tag . self::renderAttributes($htmlOptions);
        if ($content === false) {
            return $closeTag ? $html . ' />' : $html . '>';
        }
        return $closeTag ? "$html>$content</$tag>" : "$html>$content";
    }

    public static function link(string $text, mixed $url = '#', array $htmlOptions = []): string
    {
        $htmlOptions['href'] = self::normalizeUrl($url);
        return self::tag('a', $htmlOptions, $text);
    }

    public static function mailto(string $text, string $email = '', array $htmlOptions = []): string
    {
        return self::link($text, 'mailto:' . ($email === '' ? $text : $email), $htmlOptions);
    }

    public static function image(string $src, string $alt = '', array $htmlOptions = []): string
    {
        return self::tag('img', ['src' => $src, 'alt' => $alt] + $htmlOptions);
    }

    public static function normalizeUrl(mixed $url): string
    {
        if (is_array($url)) {
            $route = (string) array_shift($url);
            return Yii::app()->createUrl($route, $url);
        }
        return (string) $url;
    }

    public static function renderAttributes(array $htmlOptions): string
    {
        $html = '';
        foreach ($htmlOptions as $name => $value) {
            if ($value !== null && $value !== false) {
                $html .= ' ' . $name . '="' . self::encode($value === true ? $name : $value) . '"';
            }
        }
        return $html;
    }

    public static function __callStatic(string $name, array $arguments): mixed
    {
        Harness::warn("CHtml::$name() is not stubbed; it returned an empty string");
        return '';
    }
}

/**
 * Mirrors dcwms' ThemeStyle: a non-empty `params.design[group][key]` wins, then the defaults,
 * here `theme` from the settings, looked up case-insensitively. A key without a default
 * falls back to `contentBackgroundColor`, as the real class does.
 */
final class ThemeStyle
{
    public static function get(string $group, string $key): string
    {
        $custom = Harness::$config['params']['design'][$group][$key] ?? '';
        if ($custom !== '') {
            return (string) $custom;
        }
        $defaults = array_change_key_case((array) (Harness::$config['theme'][$group] ?? []), CASE_LOWER);
        if (isset($defaults[strtolower($key)])) {
            return (string) $defaults[strtolower($key)];
        }
        $fallback = (string) ($defaults['contentbackgroundcolor'] ?? '');
        Harness::warn(
            "ThemeStyle::get('$group', '$key') has no default; it falls back to contentBackgroundColor ($fallback)",
            Harness::fix('settings', ['theme', $group, strtolower($key)], $fallback),
        );
        return $fallback;
    }

    public static function __callStatic(string $name, array $arguments): mixed
    {
        Harness::warn("ThemeStyle::$name() is not stubbed; it returned null");
        return null;
    }
}

/** `$this` inside a view: renders partials relative to the view, like CController::renderPartial. */
final class ViewContext
{
    public function __construct(private string $templatesDir)
    {
    }

    public function renderFile(string $__file, array $__data = []): void
    {
        extract($__data, EXTR_SKIP);
        include Harness::source($__file);
    }

    public function renderPartial(string $view, mixed $data = null, bool $return = false, bool $processOutput = false): ?string
    {
        $caller = Harness::realPath(debug_backtrace(DEBUG_BACKTRACE_IGNORE_ARGS, 1)[0]['file'] ?? $this->templatesDir);
        $file = $this->resolve($view, dirname($caller));
        if ($file === null) {
            Harness::warn("partial \"$view\" not found next to " . basename($caller) . ' or in the templates folder');
            return $return ? '' : null;
        }
        return $this->renderViewFile($file, $data, $return);
    }

    /** Renders a view file given by its path, as CBaseController::renderFile does. */
    public function renderViewFile(string $file, mixed $data = null, bool $return = false): ?string
    {
        $candidates = Harness::aliasCandidates($file);
        $found = array_values(array_filter($candidates, 'is_file'))[0] ?? null;
        if ($found === null) {
            Harness::warn(
                'view file not found in ' . implode(', ', $candidates)
                . ': add the folder that has it to "aliases" in the settings, such as "application": ["<overwrite>/protected", "<base>/protected"]',
            );
            return $return ? '' : null;
        }
        $file = $found;
        ob_start();
        $this->renderFile($file, is_array($data) ? $data : []);
        $html = ob_get_clean();
        if ($return) {
            return $html;
        }
        echo $html;
        return null;
    }

    public function render(string $view, mixed $data = null, bool $return = false): ?string
    {
        return $this->renderPartial($view, $data, $return);
    }

    public function createUrl(string $route, array $params = [], string $ampersand = '&'): string
    {
        return Yii::app()->createUrl($route, $params, $ampersand);
    }

    public function createAbsoluteUrl(string $route, array $params = [], string $schema = '', string $ampersand = '&'): string
    {
        return Yii::app()->createAbsoluteUrl($route, $params, $schema, $ampersand);
    }

    public function __get(string $name): mixed
    {
        Harness::warn("\$this->$name is not stubbed; it is null");
        return null;
    }

    public function __call(string $name, array $arguments): mixed
    {
        Harness::warn("\$this->$name() is not stubbed; it returned null");
        return null;
    }

    private function resolve(string $view, string $currentDir): ?string
    {
        $name = str_ends_with($view, '.php') ? $view : "$view.php";
        $candidates = str_starts_with($name, '/')
            ? [$this->templatesDir . '/' . ltrim($name, '/')]
            : ["$currentDir/$name", $this->templatesDir . "/$name"];
        foreach ($candidates as $candidate) {
            if (is_file($candidate)) {
                return $candidate;
            }
        }
        return null;
    }
}

/** PHP reports `Undefined constant "NAME"` and `Undefined constant Class::NAME`. */
function undefinedConstantFix(Throwable $exception): ?array
{
    $message = $exception->getMessage();
    if (preg_match('/^Undefined constant "(\w+)"$/', $message, $match)) {
        return Harness::fix('settings', ['constants', $match[1]], $match[1]);
    }
    if (preg_match('/^Undefined constant (\w+)::(\w+)$/', $message, $match)) {
        return Harness::fix('settings', ['classConstants', $match[1], $match[2]], $match[2]);
    }
    return null;
}

// --- main ---

ini_set('display_errors', '0');
error_reporting(E_ALL);
set_time_limit(10);
ob_start();
register_shutdown_function([Harness::class, 'finish']);

set_error_handler(function (int $type, string $message, string $file, int $line): bool {
    $level = match ($type) {
        E_DEPRECATED, E_USER_DEPRECATED => 'deprecated',
        E_NOTICE, E_USER_NOTICE => 'notice',
        default => 'warning',
    };
    $fix = preg_match('/^Undefined variable \$(\w+)$/', $message, $match)
        ? Harness::fix('fixture', ['variables', $match[1]], $match[1])
        : null;
    Harness::record($level, $message, $file, $line, $fix);
    return true;
});

try {
    Harness::boot(stream_get_contents(STDIN));
} catch (JsonException $exception) {
    Harness::fail('invalid render request: ' . $exception->getMessage(), null, null);
    exit;
}

foreach (Harness::$config['constants'] ?? [] as $name => $value) {
    if (!defined($name)) {
        define($name, $value);
    }
}

$view = Harness::$view = new ViewContext(Harness::templatesDir());
$variables = [];
foreach (get_object_vars(Harness::$data->variables ?? new stdClass()) as $name => $value) {
    $variables[$name] = Harness::wrap($value, ['variables', $name]);
}

ob_start();
try {
    $view->renderFile((string) Harness::$config['template'], $variables);
} catch (Throwable $exception) {
    Harness::fail(
        get_class($exception) . ': ' . $exception->getMessage(),
        $exception->getFile(),
        $exception->getLine(),
        undefinedConstantFix($exception),
    );
}
$content = ob_get_clean();

$layout = Harness::$config['layout'] ?? null;
if ($layout === null) {
    echo $content;
} else {
    try {
        $view->renderFile((string) $layout, ['content' => $content]);
    } catch (Throwable $exception) {
        Harness::fail('layout: ' . get_class($exception) . ': ' . $exception->getMessage(), $exception->getFile(), $exception->getLine());
    }
}
