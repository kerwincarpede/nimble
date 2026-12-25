const TEST_LOCALE = "en-US";

let locale = TEST_LOCALE;

export function setLocale(next: string): void {
  locale = next;
}

export function resetLocale(): void {
  locale = TEST_LOCALE;
}

type Locales = Intl.LocalesArgument;

function followsLocale<T extends typeof Intl.NumberFormat | typeof Intl.DateTimeFormat>(format: T): T {
  const pinned = ([locales, ...rest]: unknown[]) => [locales ?? locale, ...rest];
  return new Proxy(format, {
    construct: (target, args, newTarget) => Reflect.construct(target, pinned(args), newTarget) as object,
    apply: (target, self, args) => Reflect.apply(target as (...args: unknown[]) => unknown, self, pinned(args)),
  });
}

export function pinLocale(): void {
  Intl.NumberFormat = followsLocale(Intl.NumberFormat);
  Intl.DateTimeFormat = followsLocale(Intl.DateTimeFormat);

  const number = Number.prototype.toLocaleString;
  Number.prototype.toLocaleString = function (locales?: Locales, options?: Intl.NumberFormatOptions) {
    return number.call(this, locales ?? locale, options);
  };
  for (const name of ["toLocaleString", "toLocaleDateString", "toLocaleTimeString"] as const) {
    const date = Date.prototype[name] as (locales?: Locales, options?: Intl.DateTimeFormatOptions) => string;
    Date.prototype[name] = function (this: Date, locales?: Locales, options?: Intl.DateTimeFormatOptions) {
      return date.call(this, locales ?? locale, options);
    };
  }
  const compare = String.prototype.localeCompare;
  String.prototype.localeCompare = function (that: string, locales?: Locales, options?: Intl.CollatorOptions) {
    return compare.call(this, that, (locales ?? locale) as string, options);
  };
}
