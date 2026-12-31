export type HostCallback = (error: unknown) => boolean;
export type ErrorHandlerCallback = (this: ErrorHandlerContext, error: unknown) => boolean;
export const ERROR_HANDLER_CALLBACK = Symbol("error_handler.callback");
export type ErrorHandlerContext = {
  [ERROR_HANDLER_CALLBACK]?: ErrorHandlerCallback | undefined;
};
